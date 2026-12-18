// SPDX-License-Identifier: GPL-2.0-or-later
//! Zero-allocation `#![no_std]` network & binary protocol parsers/encoders:
//! 1. VMC / OSC UDP binary packet & `#bundle` parser (with `Head` quaternion -> Euler).
//! 2. Constant-time byte comparison + strict RFC 6455 WebSocket header parser.
//! 3. PTZ binary frame encoders (VISCA-over-IP UDP framing + Pelco-D checksum).

extern "C" {
    fn atan2(y: f64, x: f64) -> f64;
    fn asin(x: f64) -> f64;
}

const PI_F64: f64 = core::f64::consts::PI;
const RAD_TO_DEG: f64 = 180.0 / PI_F64;

/// Parsed VMC/OSC event stored in caller-provided flat slice (zero heap allocations).
/// - `kind == 1`: `/VMC/Ext/Blend/Val` -> `v0` = clamped `[0.0, 1.0]`, `blend_slot` = fast slot ID
/// - `kind == 2`: `/VMC/Ext/Bone/Pos` -> `v0..=v3` = quaternion `[qx, qy, qz, qw]`
/// - `kind == 3`: `/VMC/Ext/Bone/Pos` for `"Head"` -> `v0..=v3` = `[qx, qy, qz, qw]`, `v4..=v6` = `[pitch, yaw, roll]` deg
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ObsRustVmcEvent {
    pub kind: u8,
    pub blend_slot: u8,
    pub _pad: u16,
    pub name_off: u32,
    pub name_len: u32,
    pub v0: f32,
    pub v1: f32,
    pub v2: f32,
    pub v3: f32,
    pub v4: f32,
    pub v5: f32,
    pub v6: f32,
}

pub const VMC_SLOT_NONE: u8 = 0;
pub const VMC_SLOT_MOUTH_A: u8 = 1;
pub const VMC_SLOT_MOUTH_I: u8 = 2;
pub const VMC_SLOT_MOUTH_U: u8 = 3;
pub const VMC_SLOT_MOUTH_E: u8 = 4;
pub const VMC_SLOT_MOUTH_O: u8 = 5;
pub const VMC_SLOT_BLINK_L: u8 = 6;
pub const VMC_SLOT_BLINK_R: u8 = 7;
pub const VMC_SLOT_HAPPY: u8 = 8;
pub const VMC_SLOT_SAD: u8 = 9;
pub const VMC_SLOT_ANGRY: u8 = 10;
pub const VMC_SLOT_SURPRISED: u8 = 11;

#[inline]
fn is_valid_osc_ident(s: &[u8]) -> bool {
    if s.is_empty() || s.len() > 64 {
        return false;
    }
    for &b in s {
        let ok = b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || b == b'-';
        if !ok {
            return false;
        }
    }
    true
}

#[inline]
fn eq_ignore_ascii_case(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0usize;
    while i < a.len() {
        if a[i].to_ascii_lowercase() != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

#[inline]
fn classify_blend_slot(name: &[u8]) -> u8 {
    if eq_ignore_ascii_case(name, b"a")
        || eq_ignore_ascii_case(name, b"aa")
        || eq_ignore_ascii_case(name, b"jawopen")
    {
        VMC_SLOT_MOUTH_A
    } else if eq_ignore_ascii_case(name, b"i") || eq_ignore_ascii_case(name, b"ih") {
        VMC_SLOT_MOUTH_I
    } else if eq_ignore_ascii_case(name, b"u") || eq_ignore_ascii_case(name, b"ou") {
        VMC_SLOT_MOUTH_U
    } else if eq_ignore_ascii_case(name, b"e") || eq_ignore_ascii_case(name, b"ee") {
        VMC_SLOT_MOUTH_E
    } else if eq_ignore_ascii_case(name, b"o") || eq_ignore_ascii_case(name, b"oh") {
        VMC_SLOT_MOUTH_O
    } else if eq_ignore_ascii_case(name, b"blink_l")
        || eq_ignore_ascii_case(name, b"blinkleft")
        || eq_ignore_ascii_case(name, b"eyeblinkleft")
    {
        VMC_SLOT_BLINK_L
    } else if eq_ignore_ascii_case(name, b"blink_r")
        || eq_ignore_ascii_case(name, b"blinkright")
        || eq_ignore_ascii_case(name, b"eyeblinkright")
    {
        VMC_SLOT_BLINK_R
    } else if eq_ignore_ascii_case(name, b"joy")
        || eq_ignore_ascii_case(name, b"happy")
        || eq_ignore_ascii_case(name, b"fun")
    {
        VMC_SLOT_HAPPY
    } else if eq_ignore_ascii_case(name, b"sorrow")
        || eq_ignore_ascii_case(name, b"sad")
        || eq_ignore_ascii_case(name, b"sadness")
    {
        VMC_SLOT_SAD
    } else if eq_ignore_ascii_case(name, b"angry") || eq_ignore_ascii_case(name, b"anger") {
        VMC_SLOT_ANGRY
    } else if eq_ignore_ascii_case(name, b"surprised") || eq_ignore_ascii_case(name, b"surprise") {
        VMC_SLOT_SURPRISED
    } else {
        VMC_SLOT_NONE
    }
}

#[inline]
fn read_osc_str(data: &[u8], off: usize, end: usize) -> Option<(usize, usize, usize)> {
    if off >= end {
        return None;
    }
    let mut i = off;
    while i < end && data[i] != 0 {
        i += 1;
    }
    let str_len = i - off;
    if i >= end {
        return None;
    }
    let next = ((i + 1) + 3) & !3;
    Some((off, str_len, next.min(end)))
}

#[inline]
fn rd_be_i32(data: &[u8], off: usize) -> i32 {
    i32::from_be_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
}

#[inline]
fn rd_be_f32(data: &[u8], off: usize) -> f32 {
    f32::from_be_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
}

/// Iterative, stack-bounded VMC/OSC packet & `#bundle` parser.
/// Never recurses unboundedly (hard stack depth limit = 8, max 64 events/packet).
#[no_mangle]
pub unsafe extern "C" fn obs_rust_parse_vmc_osc(
    data: *const u8,
    len: usize,
    out_events: *mut ObsRustVmcEvent,
    max_events: usize,
) -> usize {
    if data.is_null() || out_events.is_null() || len < 8 || max_events == 0 {
        return 0;
    }
    let buf = core::slice::from_raw_parts(data, len);
    let out = core::slice::from_raw_parts_mut(out_events, max_events);

    // Explicit stack of `(start, end, depth)` frames — prevents recursion stack overflow
    let mut stack = [(0usize, 0usize, 0u8); 32];
    let mut sp = 1usize;
    stack[0] = (0, len, 0);
    let mut count = 0usize;

    while sp > 0 && count < max_events {
        sp -= 1;
        let (off, end, depth) = stack[sp];
        if end < off || end - off < 8 {
            continue;
        }
        let Some((addr_off, addr_len, mut p)) = read_osc_str(buf, off, end) else {
            continue;
        };
        let addr = &buf[addr_off..addr_off + addr_len];
        if addr == b"#bundle" {
            if depth >= 8 || p + 8 > end {
                continue;
            }
            p += 8; // skip 64-bit NTP timetag
            // Collect child spans in a small local array, then push in reverse order
            // so events are emitted in original wire order.
            let mut elems = [(0usize, 0usize); 32];
            let mut ne = 0usize;
            while p + 4 <= end && ne < elems.len() {
                let elem_len = rd_be_i32(buf, p);
                p += 4;
                if elem_len <= 0 {
                    break;
                }
                let el = elem_len as usize;
                if p.saturating_add(el) > end {
                    break;
                }
                elems[ne] = (p, p + el);
                ne += 1;
                p += el;
            }
            while ne > 0 && sp < stack.len() {
                ne -= 1;
                stack[sp] = (elems[ne].0, elems[ne].1, depth + 1);
                sp += 1;
            }
            continue;
        }

        if p >= end || buf[p] != b',' {
            continue;
        }
        let Some((tag_off, tag_len, p_after_tags)) = read_osc_str(buf, p, end) else {
            continue;
        };
        p = p_after_tags;
        let tags = &buf[tag_off..tag_off + tag_len];

        if addr == b"/VMC/Ext/Blend/Val" && tags.len() >= 3 && &tags[..3] == b",sf" {
            let Some((name_off, name_len, p_val)) = read_osc_str(buf, p, end) else {
                continue;
            };
            if p_val + 4 > end {
                continue;
            }
            let name = &buf[name_off..name_off + name_len];
            if !is_valid_osc_ident(name) {
                continue;
            }
            let raw_val = rd_be_f32(buf, p_val);
            if !raw_val.is_finite() {
                continue;
            }
            let val = raw_val.clamp(0.0, 1.0);
            out[count] = ObsRustVmcEvent {
                kind: 1,
                blend_slot: classify_blend_slot(name),
                _pad: 0,
                name_off: name_off as u32,
                name_len: name_len as u32,
                v0: val,
                ..ObsRustVmcEvent::default()
            };
            count += 1;
        } else if addr == b"/VMC/Ext/Bone/Pos" && tags.len() >= 9 && &tags[..9] == b",sfffffff" {
            let Some((name_off, name_len, p_val)) = read_osc_str(buf, p, end) else {
                continue;
            };
            if p_val + 28 > end {
                continue;
            }
            let name = &buf[name_off..name_off + name_len];
            if !is_valid_osc_ident(name) {
                continue;
            }
            let qx = rd_be_f32(buf, p_val + 12);
            let qy = rd_be_f32(buf, p_val + 16);
            let qz = rd_be_f32(buf, p_val + 20);
            let qw = rd_be_f32(buf, p_val + 24);
            if !(qx.is_finite() && qy.is_finite() && qz.is_finite() && qw.is_finite()) {
                continue;
            }
            let mut ev = ObsRustVmcEvent {
                kind: 2,
                blend_slot: 0,
                _pad: 0,
                name_off: name_off as u32,
                name_len: name_len as u32,
                v0: qx,
                v1: qy,
                v2: qz,
                v3: qw,
                v4: 0.0,
                v5: 0.0,
                v6: 0.0,
            };
            if eq_ignore_ascii_case(name, b"head") {
                let qxd = qx as f64;
                let qyd = qy as f64;
                let qzd = qz as f64;
                let qwd = qw as f64;
                let sinp = 2.0 * (qwd * qxd + qyd * qzd);
                let cosp = 1.0 - 2.0 * (qxd * qxd + qyd * qyd);
                let pitch_rad = atan2(sinp, cosp);
                let siny = 2.0 * (qwd * qyd - qzd * qxd);
                let yaw_rad = if siny >= 1.0 {
                    PI_F64 * 0.5
                } else if siny <= -1.0 {
                    -PI_F64 * 0.5
                } else {
                    asin(siny)
                };
                let sinr = 2.0 * (qwd * qzd + qxd * qyd);
                let cosr = 1.0 - 2.0 * (qyd * qyd + qzd * qzd);
                let roll_rad = atan2(sinr, cosr);
                ev.kind = 3;
                ev.v4 = (pitch_rad * RAD_TO_DEG) as f32;
                ev.v5 = (yaw_rad * RAD_TO_DEG) as f32;
                ev.v6 = (roll_rad * RAD_TO_DEG) as f32;
            }
            out[count] = ev;
            count += 1;
        }
    }

    count
}

/// Constant-time byte-slice comparison for LAN auth tokens and WebSocket challenges.
/// Prevents early-exit timing leaks when lengths match.
#[no_mangle]
pub unsafe extern "C" fn obs_rust_const_time_eq(
    a: *const u8,
    a_len: usize,
    b: *const u8,
    b_len: usize,
) -> bool {
    if a.is_null() || b.is_null() || a_len != b_len {
        return false;
    }
    let sa = core::slice::from_raw_parts(a, a_len);
    let sb = core::slice::from_raw_parts(b, b_len);
    let mut diff: u8 = 0;
    let mut i = 0usize;
    while i < a_len {
        diff |= sa[i] ^ sb[i];
        i += 1;
    }
    core::hint::black_box(diff) == 0
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ObsRustWsHeader {
    /// `1` = valid header, `0` = need more bytes, `-1` = RFC 6455 protocol violation
    pub status: i32,
    pub opcode: u8,
    pub fin: u8,
    pub masked: u8,
    pub hdr_len: u8,
    pub mask_le: u32,
    pub payload_len: u64,
}

/// Strict RFC 6455 WebSocket frame header parser/validator.
/// When `require_masked == true` (client -> server), rejects unmasked frames.
/// Rejects non-zero RSV bits, fragmented control frames, control payloads > 125,
/// MSB-set 64-bit lengths, and payloads exceeding `max_payload`.
#[no_mangle]
pub unsafe extern "C" fn obs_rust_ws_parse_hdr(
    buf: *const u8,
    len: usize,
    max_payload: u64,
    require_masked: bool,
) -> ObsRustWsHeader {
    let mut out = ObsRustWsHeader::default();
    if buf.is_null() || len < 2 {
        out.status = 0;
        return out;
    }
    let s = core::slice::from_raw_parts(buf, len);
    let b0 = s[0];
    let b1 = s[1];
    let fin = (b0 & 0x80) != 0;
    let rsv = b0 & 0x70;
    let opcode = b0 & 0x0F;
    let masked = (b1 & 0x80) != 0;
    let short_len = b1 & 0x7F;

    if rsv != 0 || (require_masked && !masked) {
        out.status = -1;
        return out;
    }
    // RFC 6455 control frames (opcode >= 8) must have FIN=1 and payload <= 125
    if opcode >= 8 && (!fin || short_len > 125) {
        out.status = -1;
        return out;
    }

    let mut pos = 2usize;
    let payload_len: u64 = if short_len < 126 {
        short_len as u64
    } else if short_len == 126 {
        if len < 4 {
            out.status = 0;
            return out;
        }
        pos = 4;
        u16::from_be_bytes([s[2], s[3]]) as u64
    } else {
        if len < 10 {
            out.status = 0;
            return out;
        }
        if (s[2] & 0x80) != 0 {
            out.status = -1;
            return out;
        }
        pos = 10;
        u64::from_be_bytes([s[2], s[3], s[4], s[5], s[6], s[7], s[8], s[9]])
    };

    if payload_len > max_payload {
        out.status = -1;
        return out;
    }

    let mask_le = if masked {
        if len < pos + 4 {
            out.status = 0;
            return out;
        }
        let m = u32::from_le_bytes([s[pos], s[pos + 1], s[pos + 2], s[pos + 3]]);
        pos += 4;
        m
    } else {
        0
    };

    out.status = 1;
    out.opcode = opcode;
    out.fin = u8::from(fin);
    out.masked = u8::from(masked);
    out.hdr_len = pos as u8;
    out.mask_le = mask_le;
    out.payload_len = payload_len;
    out
}

/// Encodes a 7-byte Pelco-D packet (`0xFF, addr, cmd1, cmd2, d1, d2, checksum`)
/// with modulo-256 checksum. Returns 7 on success or 0 if `cap < 7`.
#[no_mangle]
pub unsafe extern "C" fn obs_rust_ptz_pelco_d(
    addr: i32,
    cmd1: u8,
    cmd2: u8,
    d1: u8,
    d2: u8,
    dst: *mut u8,
    cap: usize,
) -> usize {
    if dst.is_null() || cap < 7 {
        return 0;
    }
    let a = addr.clamp(1, 255) as u8;
    let sum = a
        .wrapping_add(cmd1)
        .wrapping_add(cmd2)
        .wrapping_add(d1)
        .wrapping_add(d2);
    let out = core::slice::from_raw_parts_mut(dst, 7);
    out[0] = 0xFF;
    out[1] = a;
    out[2] = cmd1;
    out[3] = cmd2;
    out[4] = d1;
    out[5] = d2;
    out[6] = sum;
    7
}

#[inline]
fn round_clamp_u8(v: f32, max_val: i32) -> u8 {
    let abs_v = if v < 0.0 { -v } else { v };
    let scaled = abs_v * (max_val as f32) + 0.5;
    let i = if scaled.is_finite() && scaled > 0.0 {
        scaled as i32
    } else {
        0
    };
    i.clamp(0, max_val) as u8
}

/// Encodes a Pelco-D Pan/Tilt/Zoom movement packet directly from normalized
/// `[-1.0, 1.0]` axes. Returns 7 on success or 0 on error.
#[no_mangle]
pub unsafe extern "C" fn obs_rust_ptz_pelco_d_move(
    addr: i32,
    pan: f32,
    tilt: f32,
    zoom: f32,
    dst: *mut u8,
    cap: usize,
) -> usize {
    let mut cmd2: u8 = 0;
    if pan > 0.01 {
        cmd2 |= 0x02; // Right
    } else if pan < -0.01 {
        cmd2 |= 0x04; // Left
    }
    if tilt > 0.01 {
        cmd2 |= 0x08; // Up
    } else if tilt < -0.01 {
        cmd2 |= 0x10; // Down
    }
    if zoom > 0.01 {
        cmd2 |= 0x20; // Zoom Tele
    } else if zoom < -0.01 {
        cmd2 |= 0x40; // Zoom Wide
    }
    let p_spd = round_clamp_u8(pan, 0x3F);
    let t_spd = round_clamp_u8(tilt, 0x3F);
    obs_rust_ptz_pelco_d(addr, 0x00, cmd2, p_spd, t_spd, dst, cap)
}

/// Wraps a raw VISCA command payload with the Sony/PTZOptics 8-byte VISCA-over-IP
/// UDP header (`0x01, 0x00, len_be16, seq_be32`). Returns `8 + payload_len` or 0.
#[no_mangle]
pub unsafe extern "C" fn obs_rust_ptz_visca_wrap_udp(
    seq: u32,
    payload: *const u8,
    payload_len: usize,
    dst: *mut u8,
    cap: usize,
) -> usize {
    if payload.is_null() || dst.is_null() || payload_len == 0 || payload_len > 64 {
        return 0;
    }
    let total = 8 + payload_len;
    if total > cap {
        return 0;
    }
    let src = core::slice::from_raw_parts(payload, payload_len);
    let out = core::slice::from_raw_parts_mut(dst, total);
    out[0] = 0x01;
    out[1] = 0x00;
    out[2] = ((payload_len >> 8) & 0xFF) as u8;
    out[3] = (payload_len & 0xFF) as u8;
    out[4..8].copy_from_slice(&seq.to_be_bytes());
    out[8..total].copy_from_slice(src);
    total
}
