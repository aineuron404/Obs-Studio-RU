// SPDX-License-Identifier: GPL-2.0-or-later
//! Safe `#![no_std]` H.264 / HEVC Annex-B bitstream inspector.
//! Replaces duplicated raw-pointer start-code / SPS / VPS / IDR checks in
//! `android-encoders.cpp`, `android-srt.cpp`, and `android-rist.cpp`.

/// Checks whether `data[0..len]` begins with a valid 3-byte (`00 00 01`) or
/// 4-byte (`00 00 00 01`) Annex-B start code.
#[inline]
pub fn is_annexb_start_slice(s: &[u8]) -> bool {
    if s.len() < 4 {
        return false;
    }
    s[0] == 0 && s[1] == 0 && (s[2] == 1 || (s[2] == 0 && s[3] == 1))
}

/// Finds the byte offset of the next Annex-B start code (`00 00 01` or
/// `00 00 00 01`) at or after `from`, returning `(start_code_off, sc_len)` or `None`.
#[inline]
pub fn find_next_start_code(s: &[u8], from: usize) -> Option<(usize, usize)> {
    if s.len() < 3 || from >= s.len() {
        return None;
    }
    let mut i = from;
    let end = s.len();
    while i + 3 <= end {
        if s[i] == 0 && s[i + 1] == 0 {
            if s[i + 2] == 1 {
                return Some((i, 3));
            }
            if s[i + 2] == 0 && i + 4 <= end && s[i + 3] == 1 {
                return Some((i, 4));
            }
        }
        i += 1;
    }
    None
}

/// Inspects Annex-B NAL units for codec parameter sets (H.264 SPS = 7,
/// HEVC VPS = 32 / SPS = 33). Checks up to the first 6 NAL units so an AUD
/// (`NAL 9` / `NAL 35`) or SEI preceding SPS/VPS is handled safely.
#[inline]
pub fn annexb_has_config_nal_slice(s: &[u8], is_hevc: bool) -> bool {
    let mut pos = 0usize;
    let mut scanned = 0usize;
    while scanned < 6 {
        let Some((sc_off, sc_len)) = find_next_start_code(s, pos) else {
            break;
        };
        let nal_off = sc_off + sc_len;
        if nal_off >= s.len() {
            break;
        }
        let hdr = s[nal_off];
        if is_hevc {
            let nal_type = (hdr >> 1) & 0x3F;
            if nal_type == 32 || nal_type == 33 {
                return true;
            }
            // Stop once we reach a VCL slice NAL (0..=31)
            if nal_type <= 31 {
                return false;
            }
        } else {
            let nal_type = hdr & 0x1F;
            if nal_type == 7 {
                return true;
            }
            // Stop once we reach a VCL slice NAL (1..=5)
            if (1..=5).contains(&nal_type) {
                return false;
            }
        }
        pos = nal_off + 1;
        scanned += 1;
    }
    false
}

/// Scans Annex-B NAL units for a random-access keyframe:
/// - H.264: IDR slice (`nal_type == 5`)
/// - HEVC: IRAP picture (`nal_type` in `16..=21`: BLA / IDR / CRA)
#[inline]
pub fn annexb_is_keyframe_slice(s: &[u8], is_hevc: bool) -> bool {
    let mut pos = 0usize;
    let mut scanned = 0usize;
    while scanned < 32 {
        let Some((sc_off, sc_len)) = find_next_start_code(s, pos) else {
            break;
        };
        let nal_off = sc_off + sc_len;
        if nal_off >= s.len() {
            break;
        }
        let hdr = s[nal_off];
        if is_hevc {
            let nal_type = (hdr >> 1) & 0x3F;
            if (16..=21).contains(&nal_type) {
                return true;
            }
        } else {
            let nal_type = hdr & 0x1F;
            if nal_type == 5 {
                return true;
            }
        }
        pos = nal_off + 1;
        scanned += 1;
    }
    false
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_is_annexb_start(data: *const u8, len: usize) -> bool {
    if data.is_null() || len < 4 {
        return false;
    }
    is_annexb_start_slice(core::slice::from_raw_parts(data, len))
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_annexb_has_config_nal(
    data: *const u8,
    len: usize,
    is_hevc: bool,
) -> bool {
    if data.is_null() || len < 4 {
        return false;
    }
    annexb_has_config_nal_slice(core::slice::from_raw_parts(data, len), is_hevc)
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_annexb_is_keyframe(
    data: *const u8,
    len: usize,
    is_hevc: bool,
) -> bool {
    if data.is_null() || len < 4 {
        return false;
    }
    annexb_is_keyframe_slice(core::slice::from_raw_parts(data, len), is_hevc)
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_find_next_start_code(
    data: *const u8,
    len: usize,
    from: usize,
    out_sc_len: *mut usize,
) -> usize {
    if data.is_null() || len < 3 || from >= len {
        if !out_sc_len.is_null() {
            *out_sc_len = 0;
        }
        return usize::MAX;
    }
    match find_next_start_code(core::slice::from_raw_parts(data, len), from) {
        Some((off, sc_len)) => {
            if !out_sc_len.is_null() {
                *out_sc_len = sc_len;
            }
            off
        }
        None => {
            if !out_sc_len.is_null() {
                *out_sc_len = 0;
            }
            usize::MAX
        }
    }
}
