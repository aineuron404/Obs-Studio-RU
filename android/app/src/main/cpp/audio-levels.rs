// SPDX-License-Identifier: GPL-2.0-or-later
#![no_std]
use core::arch::aarch64::*;

// Same ABI as AudioLevels in android-audio-simd.h.
#[repr(C)]
pub struct AudioLevels {
    peak: i32,
    energy: f64,
}

/// The caller owns at least n PCM16 samples until this call returns.
#[no_mangle]
pub unsafe extern "C" fn obs_rust_levels(input: *const i16, n: i32, rms: bool) -> AudioLevels {
    if input.is_null() || n <= 0 {
        return AudioLevels { peak: 0, energy: 0.0 };
    }
    if rms { measure::<true>(input, n as usize) } else { measure::<false>(input, n as usize) }
}

#[inline(always)]
unsafe fn measure<const RMS: bool>(mut p: *const i16, mut n: usize) -> AudioLevels {
    let mut maxima = vdupq_n_u16(0);
    let mut sums = vdupq_n_u64(0);
    // Keep independent reduction chains for the two halves of each block.
    let mut maxima_b = maxima;
    let mut sums_b = sums;
    while n >= 16 {
        let pair = vld1q_s16_x2(p);
        let a = vreinterpretq_u16_s16(vabsq_s16(pair.0));
        let b = vreinterpretq_u16_s16(vabsq_s16(pair.1));
        maxima = vmaxq_u16(a, maxima);
        maxima_b = vmaxq_u16(b, maxima_b);
        if RMS {
            let lo = vget_low_u16(a);
            let hi = vget_high_u16(a);
            sums = vpadalq_u32(sums, vmull_u16(lo, lo));
            sums = vpadalq_u32(sums, vmull_u16(hi, hi));
            let lo = vget_low_u16(b);
            let hi = vget_high_u16(b);
            sums_b = vpadalq_u32(sums_b, vmull_u16(lo, lo));
            sums_b = vpadalq_u32(sums_b, vmull_u16(hi, hi));
        }
        p = p.add(16);
        n -= 16;
    }
    maxima = vmaxq_u16(maxima, maxima_b);
    if RMS { sums = vaddq_u64(sums, sums_b); }
    while n >= 8 {
        // Unsigned magnitude includes 32768 for i16::MIN.
        let a = vreinterpretq_u16_s16(vabsq_s16(vld1q_s16(p)));
        maxima = vmaxq_u16(a, maxima);
        if RMS {
            let lo = vget_low_u16(a);
            let hi = vget_high_u16(a);
            sums = vpadalq_u32(sums, vmull_u16(lo, lo));
            sums = vpadalq_u32(sums, vmull_u16(hi, hi));
        }
        p = p.add(8);
        n -= 8;
    }
    let mut peak = vmaxvq_u16(maxima) as i32;
    let mut energy = vaddvq_u64(sums);
    while n != 0 {
        let sample = p.read_unaligned() as i32;
        peak = peak.max(sample.abs());
        if RMS { energy += (sample * sample) as u64; }
        p = p.add(1);
        n -= 1;
    }
    AudioLevels { peak, energy: energy as f64 / 1073741824.0 }
}

#[cfg(media)]
mod media;
