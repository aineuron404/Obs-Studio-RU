// SPDX-License-Identifier: GPL-2.0-or-later
#[cfg(target_arch = "aarch64")]
use core::arch::aarch64::*;

/// ARM64 NEON RFC 6455 WebSocket payload masking / unmasking (16 bytes/iter).
#[no_mangle]
pub unsafe extern "C" fn obs_rust_ws_mask_inplace(data: *mut u8, len: usize, mask_le: u32) {
    if data.is_null() || len == 0 {
        return;
    }
    let mask_bytes = mask_le.to_le_bytes();
    let mut i = 0usize;
    #[cfg(target_arch = "aarch64")]
    {
        let vmask = vreinterpretq_u8_u32(vdupq_n_u32(mask_le));
        while i + 16 <= len {
            let p = data.add(i);
            let v = vld1q_u8(p);
            vst1q_u8(p, veorq_u8(v, vmask));
            i += 16;
        }
    }
    while i < len {
        *data.add(i) ^= mask_bytes[i & 3];
        i += 1;
    }
}

#[inline(always)]
fn b64_val(b: u8) -> i8 {
    match b {
        b'A'..=b'Z' => (b - b'A') as i8,
        b'a'..=b'z' => (b - b'a' + 26) as i8,
        b'0'..=b'9' => (b - b'0' + 52) as i8,
        b'+' | b'-' => 62,
        b'/' | b'_' => 63,
        b'=' => -2,
        b' ' | b'\t' | b'\r' | b'\n' => -3,
        _ => -1,
    }
}

/// Zero-allocation fast Base64 decoder. Returns decoded length or -1 on error/overflow.
#[no_mangle]
pub unsafe extern "C" fn obs_rust_base64_decode(
    src: *const u8,
    src_len: usize,
    dst: *mut u8,
    dst_cap: usize,
) -> isize {
    if src.is_null() || dst.is_null() {
        return -1;
    }
    let input = core::slice::from_raw_parts(src, src_len);
    let output = core::slice::from_raw_parts_mut(dst, dst_cap);

    let mut out_pos = 0usize;
    let mut quad = [0u8; 4];
    let mut qlen = 0usize;
    let mut i = 0usize;

    // Fast path for clean 4-char blocks without whitespace or escapes
    while i + 4 <= src_len {
        let a = b64_val(input[i]);
        let b = b64_val(input[i + 1]);
        let c = b64_val(input[i + 2]);
        let d = b64_val(input[i + 3]);
        if (a | b | c | d) >= 0 && qlen == 0 {
            if out_pos + 3 > dst_cap {
                return -1;
            }
            let v = ((a as u32) << 18) | ((b as u32) << 12) | ((c as u32) << 6) | (d as u32);
            output[out_pos] = (v >> 16) as u8;
            output[out_pos + 1] = (v >> 8) as u8;
            output[out_pos + 2] = v as u8;
            out_pos += 3;
            i += 4;
            continue;
        }
        // Fallback single-byte step (handles padding, whitespace, JSON `\/` escape)
        let byte = input[i];
        i += 1;
        if byte == b'\\' && i < src_len && input[i] == b'/' {
            // JSON escaped slash `\/`
            quad[qlen] = 63;
            qlen += 1;
            i += 1;
        } else {
            let v = b64_val(byte);
            if v == -3 {
                continue;
            }
            if v == -2 {
                break;
            }
            if v < 0 {
                return -1;
            }
            quad[qlen] = v as u8;
            qlen += 1;
        }
        if qlen == 4 {
            if out_pos + 3 > dst_cap {
                return -1;
            }
            let v = ((quad[0] as u32) << 18)
                | ((quad[1] as u32) << 12)
                | ((quad[2] as u32) << 6)
                | (quad[3] as u32);
            output[out_pos] = (v >> 16) as u8;
            output[out_pos + 1] = (v >> 8) as u8;
            output[out_pos + 2] = v as u8;
            out_pos += 3;
            qlen = 0;
        }
    }

    while i < src_len {
        let byte = input[i];
        i += 1;
        if byte == b'\\' && i < src_len && input[i] == b'/' {
            quad[qlen] = 63;
            qlen += 1;
            i += 1;
        } else {
            let v = b64_val(byte);
            if v == -3 {
                continue;
            }
            if v == -2 {
                break;
            }
            if v < 0 {
                return -1;
            }
            quad[qlen] = v as u8;
            qlen += 1;
        }
        if qlen == 4 {
            if out_pos + 3 > dst_cap {
                return -1;
            }
            let v = ((quad[0] as u32) << 18)
                | ((quad[1] as u32) << 12)
                | ((quad[2] as u32) << 6)
                | (quad[3] as u32);
            output[out_pos] = (v >> 16) as u8;
            output[out_pos + 1] = (v >> 8) as u8;
            output[out_pos + 2] = v as u8;
            out_pos += 3;
            qlen = 0;
        }
    }

    if qlen == 2 {
        if out_pos + 1 > dst_cap {
            return -1;
        }
        output[out_pos] = (quad[0] << 2) | (quad[1] >> 4);
        out_pos += 1;
    } else if qlen == 3 {
        if out_pos + 2 > dst_cap {
            return -1;
        }
        output[out_pos] = (quad[0] << 2) | (quad[1] >> 4);
        output[out_pos + 1] = (quad[1] << 4) | (quad[2] >> 2);
        out_pos += 2;
    } else if qlen == 1 {
        return -1;
    }

    out_pos as isize
}

/// Scans raw UTF-8 WebSocket JSON bytes for `"imageData"`, strips optional
/// `data:image/...;base64,` URI prefix, and decodes Base64 directly into `dst`
/// with zero String/JSONObject/substring allocations.
#[no_mangle]
pub unsafe extern "C" fn obs_rust_extract_json_image_b64(
    json: *const u8,
    json_len: usize,
    dst: *mut u8,
    dst_cap: usize,
) -> isize {
    if json.is_null() || dst.is_null() || json_len < 16 {
        return -1;
    }
    let buf = core::slice::from_raw_parts(json, json_len);
    const NEEDLE: &[u8] = b"\"imageData\"";

    let mut pos = 0usize;
    let limit = json_len - NEEDLE.len();
    let mut found = None;
    while pos <= limit {
        if buf[pos] == b'"' && &buf[pos..pos + NEEDLE.len()] == NEEDLE {
            found = Some(pos + NEEDLE.len());
            break;
        }
        pos += 1;
    }
    let mut p = match found {
        Some(idx) => idx,
        None => return -1,
    };

    // Skip whitespace and ':'
    while p < json_len && matches!(buf[p], b' ' | b'\t' | b'\r' | b'\n') {
        p += 1;
    }
    if p >= json_len || buf[p] != b':' {
        return -1;
    }
    p += 1;
    while p < json_len && matches!(buf[p], b' ' | b'\t' | b'\r' | b'\n') {
        p += 1;
    }
    if p >= json_len || buf[p] != b'"' {
        return -1;
    }
    p += 1;
    let val_start = p;

    // Find closing quote (un-escaped)
    let mut val_end = val_start;
    while val_end < json_len {
        if buf[val_end] == b'"' {
            break;
        }
        if buf[val_end] == b'\\' && val_end + 1 < json_len {
            val_end += 2;
            continue;
        }
        val_end += 1;
    }
    if val_end >= json_len || val_end <= val_start {
        return -1;
    }

    // Strip optional `data:image/jpeg;base64,` prefix (search first 64 bytes for ',')
    let mut b64_start = val_start;
    let prefix_end = val_end.min(val_start + 64);
    for k in val_start..prefix_end {
        if buf[k] == b',' {
            b64_start = k + 1;
            break;
        }
    }
    if b64_start >= val_end {
        return -1;
    }

    obs_rust_base64_decode(
        buf.as_ptr().add(b64_start),
        val_end - b64_start,
        dst,
        dst_cap,
    )
}
