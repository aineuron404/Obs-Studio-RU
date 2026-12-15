// SPDX-License-Identifier: GPL-2.0-or-later
#![no_std]
use core::slice;

// The caller owns one writable RGBA bitmap. Paired frames stack black
// and white renders in the same allocation. Leave row padding intact.
#[no_mangle]
pub unsafe extern "C" fn rust_alpha(p: *mut u8, w: u32, h: u32, stride: u32, paired: bool) {
    let pitch = stride as usize;
    let bytes = w as usize * 4;
    if p.is_null() || bytes == 0 || bytes > pitch || h == 0 { return; }
    let plane = pitch * h as usize;
    if plane > isize::MAX as usize / 2 { return; }
    for y in 0..h as usize {
        #[cfg(not(simd))]
        let offset = 0;
        #[cfg(simd)]
        let mut offset = 0;
        #[cfg(simd)]
        {
            use core::arch::aarch64::*;
            let dst = p.add(y * pitch);
            if paired {
                while offset + 32 <= bytes {
                    let mut b = vld4_u8(dst.add(offset));
                    let a = vld4_u8(dst.add(plane + offset));
                    let sum = |c: uint8x8x4_t| vaddw_u8(vaddl_u8(c.0, c.1), c.2);
                    let n = vaddq_u16(vqsubq_u16(sum(a), sum(b)), vdupq_n_u16(1));
                    let div = |v| vshrn_n_u32::<16>(vmull_n_u16(v, 43691));
                    let q = vcombine_u16(div(vget_low_u16(n)), div(vget_high_u16(n)));
                    b.3 = vmvn_u8(vshrn_n_u16::<1>(q));
                    vst4_u8(dst.add(offset), b);
                    offset += 32;
                }
            } else {
                while offset + 16 <= bytes {
                    let ptr = dst.add(offset).cast::<u32>();
                    let v = vld1q_u32(ptr);
                    vst1q_u32(ptr, vbicq_u32(v, vceqq_u32(v, vdupq_n_u32(0xfffd0201))));
                    offset += 16;
                }
            }
        }
        let row = slice::from_raw_parts_mut(p.add(y * pitch + offset), bytes - offset);
        if paired {
            let white = slice::from_raw_parts(p.add(plane + y * pitch + offset), bytes - offset);
            for (b, a) in row.chunks_exact_mut(4).zip(white.chunks_exact(4)) {
                let delta = a[0] as i16 - b[0] as i16 + a[1] as i16 - b[1] as i16
                    + a[2] as i16 - b[2] as i16;
                b[3] = 255 - ((delta + 1).max(0) as u16 / 3) as u8;
            }
        } else {
            for b in row.chunks_exact_mut(4) {
                if b == [1, 2, 253, 255] { b.fill(0); }
            }
        }
    }
}
