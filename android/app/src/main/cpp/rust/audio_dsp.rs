// SPDX-License-Identifier: GPL-2.0-or-later
//! Zero-allocation `#![no_std]` audio & pixel DSP kernels:
//! 1. LocalVocal 48 kHz stereo -> 16 kHz mono integer-phase decimation + VAD energy gate.
//! 2. ARM64 NEON paired black/white HTML alpha extraction & reserved chroma-key clear.

#[cfg(target_arch = "aarch64")]
use core::arch::aarch64::*;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ObsRustLocalVocalState {
    pub pos: u32,
    pub phase: u32,
    pub count: u32,
    pub sum: f32,
    pub energy: f32,
}

/// Decimates planar stereo/mono float audio into a 16 kHz mono Whisper window
/// with zero heap allocations. Stops early and returns the number of input frames
/// consumed as soon as `out_buf` reaches `window` samples so the caller can swap
/// buffers without losing remaining samples from the input block.
#[no_mangle]
pub unsafe extern "C" fn obs_rust_localvocal_downsample(
    a: *const f32,
    b: *const f32,
    frames: u32,
    rate: u32,
    state: *mut ObsRustLocalVocalState,
    out_buf: *mut f32,
    window: u32,
    out_ready: *mut bool,
    out_silent: *mut bool,
) -> u32 {
    if !out_ready.is_null() {
        *out_ready = false;
    }
    if !out_silent.is_null() {
        *out_silent = false;
    }
    if a.is_null() || state.is_null() || out_buf.is_null() || frames == 0 || rate < 16000 || window == 0 {
        return frames;
    }
    let st = &mut *state;
    let ch_a = core::slice::from_raw_parts(a, frames as usize);
    let ch_b = if b.is_null() {
        ch_a
    } else {
        core::slice::from_raw_parts(b, frames as usize)
    };
    let dst = core::slice::from_raw_parts_mut(out_buf, window as usize);

    let mut pos = st.pos as usize;
    let mut phase = st.phase;
    let mut count = st.count;
    let mut sum = st.sum;
    let mut energy = st.energy;
    let win = window as usize;

    let mut i = 0usize;
    let n = frames as usize;
    while i < n {
        sum += (ch_a[i] + ch_b[i]) * 0.5;
        count += 1;
        phase += 16000;
        i += 1;
        if phase < rate {
            continue;
        }
        phase -= rate;
        let v = sum / (count as f32);
        count = 0;
        sum = 0.0;
        if pos < win {
            dst[pos] = v;
            pos += 1;
            energy += v * v;
        }
        if pos >= win {
            let silent = energy < (window as f32) * 0.00001_f32;
            st.pos = 0;
            st.phase = phase;
            st.count = 0;
            st.sum = 0.0;
            st.energy = 0.0;
            if !out_ready.is_null() {
                *out_ready = true;
            }
            if !out_silent.is_null() {
                *out_silent = silent;
            }
            return i as u32;
        }
    }

    st.pos = pos as u32;
    st.phase = phase;
    st.count = count;
    st.sum = sum;
    st.energy = energy;
    frames
}

/// ARM64 NEON + scalar HTML bitmap alpha extraction:
/// - `paired == true`: two vertically stacked renders (black on top, white on bottom)
///   yield per-pixel straight alpha `255 - floor(max(0, sum(white) - sum(black) + 1) / 3)`.
/// - `paired == false`: clears exact reserved key color `0xfffd0201` to transparent black.
#[no_mangle]
pub unsafe extern "C" fn obs_rust_apply_alpha(
    pixels: *mut u8,
    width: u32,
    height: u32,
    stride: u32,
    paired: bool,
) {
    if pixels.is_null() || width == 0 || height == 0 || stride < width.saturating_mul(4) {
        return;
    }
    let w = width as usize;
    let h = height as usize;
    let st = stride as usize;
    const KEY: u32 = 0xfffd_0201_u32;

    for y in 0..h {
        let row = pixels.add(y * st);
        let mut x = 0usize;
        if paired {
            let white = row.add(h * st);
            #[cfg(target_arch = "aarch64")]
            {
                let ones = vdupq_n_u16(1);
                let mul_c = vdup_n_u16(43691);
                while x + 8 <= w {
                    let a = vld4_u8(white.add(4 * x));
                    let mut b = vld4_u8(row.add(4 * x));
                    let sum_a = vaddw_u8(vaddl_u8(a.0, a.1), a.2);
                    let sum_b = vaddw_u8(vaddl_u8(b.0, b.1), b.2);
                    let n = vaddq_u16(vqsubq_u16(sum_a, sum_b), ones);
                    // floor(n / 3) = (n * 43691) >> 17 for n in [1, 766]
                    let lo = vshrn_n_u32(vmull_u16(vget_low_u16(n), mul_c), 16);
                    let hi = vshrn_n_u32(vmull_u16(vget_high_u16(n), mul_c), 16);
                    let q = vcombine_u16(lo, hi);
                    b.3 = vmvn_u8(vshrn_n_u16(q, 1));
                    vst4_u8(row.add(4 * x), b);
                    x += 8;
                }
            }
            while x < w {
                let i = x * 4;
                let delta = (*white.add(i) as i32 - *row.add(i) as i32)
                    + (*white.add(i + 1) as i32 - *row.add(i + 1) as i32)
                    + (*white.add(i + 2) as i32 - *row.add(i + 2) as i32);
                let q = if delta >= 0 { (delta + 1) / 3 } else { 0 };
                *row.add(i + 3) = (255 - q.min(255)) as u8;
                x += 1;
            }
        } else {
            #[cfg(target_arch = "aarch64")]
            {
                let vkey = vdupq_n_u32(KEY);
                while x + 4 <= w {
                    let p = row.add(4 * x);
                    let v = vreinterpretq_u32_u8(vld1q_u8(p));
                    let masked = vbicq_u32(v, vceqq_u32(v, vkey));
                    vst1q_u8(p, vreinterpretq_u8_u32(masked));
                    x += 4;
                }
            }
            while x < w {
                let p = row.add(4 * x);
                let px = u32::from_ne_bytes([*p, *p.add(1), *p.add(2), *p.add(3)]);
                if px == KEY {
                    core::ptr::write_bytes(p, 0, 4);
                }
                x += 1;
            }
        }
    }
}
