// SPDX-License-Identifier: GPL-2.0-or-later
use core::arch::aarch64::*;

#[repr(C)]
pub struct ObsRustVoiceState {
    pub write_idx: u32,
    pub pitch_phase: f32,
    pub pitch_re: f32,
    pub pitch_im: f32,
    pub robot_re: f32,
    pub robot_im: f32,
}

#[inline(always)]
fn inv_sqrt_norm(re: &mut f32, im: &mut f32) {
    let mag2 = (*re) * (*re) + (*im) * (*im);
    if mag2 > 1e-12 && (mag2 < 0.9999 || mag2 > 1.0001) {
        // One Newton-Raphson step on fast reciprocal square root
        let half = 0.5 * mag2;
        let i = 0x5f3759df_u32.wrapping_sub(mag2.to_bits() >> 1);
        let mut y = f32::from_bits(i);
        y = y * (1.5 - half * y * y);
        y = y * (1.5 - half * y * y);
        *re *= y;
        *im *= y;
    } else if mag2 <= 1e-12 {
        *re = 1.0;
        *im = 0.0;
    }
}

#[inline(always)]
unsafe fn read_delayed(ring: *const f32, mask: usize, write_idx: usize, delay: f32) -> f32 {
    let d_int = delay as usize;
    let frac = delay - (d_int as f32);
    // Ring size is power of 2: mask = size - 1.
    // readPosition = write_idx - delay -> between (write_idx - d_int - 1) and (write_idx - d_int).
    let hi = write_idx.wrapping_sub(d_int) & mask;
    let lo = hi.wrapping_sub(1) & mask;
    let s_hi = *ring.add(hi);
    let s_lo = *ring.add(lo);
    s_hi + (s_lo - s_hi) * frac
}

/// ARM64 NEON Voice Modulator DSP.
/// - Zero heap allocations.
/// - Instant 0%-CPU bypass when neither Pitch nor Robot is active.
/// - Uses complex phasor oscillator recurrence instead of 96k/s sin/cos calls.
/// - Channel-outer, frame-inner memory access for L1 cache locality & NEON FMA.
#[no_mangle]
pub unsafe extern "C" fn obs_rust_voice_mod_process(
    rings: *const *mut f32,
    ring_mask: u32,
    state: *mut ObsRustVoiceState,
    audio_planes: *const *mut f32,
    channels: u32,
    frames: u32,
    mode: i32,
    mix: f32,
    semitones: f32,
    delay_min: f32,
    delay_depth: f32,
    pitch_phase_inc: f32,
    pitch_step_re: f32,
    pitch_step_im: f32,
    robot_step_re: f32,
    robot_step_im: f32,
) {
    if state.is_null() || audio_planes.is_null() || channels == 0 || frames == 0 {
        return;
    }
    let pitch_enabled = mode == 0 && (semitones > 0.01 || semitones < -0.01) && mix > 0.0;
    let robot_enabled = mode == 1 && mix > 0.0;
    if !pitch_enabled && !robot_enabled {
        return;
    }

    let st = &mut *state;
    let ch_count = (channels as usize).min(8);
    let total_frames = frames as usize;

    if robot_enabled {
        let mut r_re = st.robot_re;
        let mut r_im = st.robot_im;
        inv_sqrt_norm(&mut r_re, &mut r_im);

        const CHUNK: usize = 256;
        let mut carrier = [0.0f32; CHUNK];
        let v_mix = vdupq_n_f32(mix);
        let v_dry_w = vdupq_n_f32(1.0 - mix);

        let mut base = 0usize;
        while base < total_frames {
            let n = (total_frames - base).min(CHUNK);
            for k in 0..n {
                carrier[k] = r_im;
                let nr = r_re * robot_step_re - r_im * robot_step_im;
                let ni = r_re * robot_step_im + r_im * robot_step_re;
                r_re = nr;
                r_im = ni;
            }
            inv_sqrt_norm(&mut r_re, &mut r_im);

            for ch in 0..ch_count {
                let plane = *audio_planes.add(ch);
                if plane.is_null() {
                    continue;
                }
                let p = plane.add(base);
                let mut i = 0usize;
                while i + 4 <= n {
                    let dry = vld1q_f32(p.add(i));
                    let c = vld1q_f32(carrier.as_ptr().add(i));
                    // out = dry * (1 - mix) + dry * c * mix = dry * (1 - mix + mix * c)
                    let gain = vfmaq_f32(v_dry_w, v_mix, c);
                    vst1q_f32(p.add(i), vmulq_f32(dry, gain));
                    i += 4;
                }
                while i < n {
                    let dry = *p.add(i);
                    *p.add(i) = dry + (dry * carrier[i] - dry) * mix;
                    i += 1;
                }
            }
            base += n;
        }
        st.robot_re = r_re;
        st.robot_im = r_im;
        return;
    }

    // Pitch-shift dual-head Hann-windowed delay line (power-of-2 ring mask, >= 4 samples)
    if rings.is_null()
        || ring_mask < 3
        || ring_mask == u32::MAX
        || (ring_mask & ring_mask.wrapping_add(1)) != 0
    {
        return;
    }
    let mask = ring_mask as usize;
    let max_delay = (mask - 2) as f32;
    let positive = semitones > 0.0;
    let mut p_phase = st.pitch_phase;
    let mut p_re = st.pitch_re;
    let mut p_im = st.pitch_im;
    inv_sqrt_norm(&mut p_re, &mut p_im);
    let mut w_base = (st.write_idx as usize) & mask;

    const CHUNK: usize = 128;
    let mut w_a = [0.0f32; CHUNK];
    let mut d_a = [0.0f32; CHUNK];
    let mut d_b = [0.0f32; CHUNK];

    let mut base = 0usize;
    while base < total_frames {
        let n = (total_frames - base).min(CHUNK);
        for k in 0..n {
            let phase_a = p_phase;
            let mut phase_b = phase_a + 0.5;
            if phase_b >= 1.0 {
                phase_b -= 1.0;
            }
            // weightA = 0.5 - 0.5 * cos(2*pi*phaseA) using complex phasor real part
            w_a[k] = 0.5 - 0.5 * p_re;
            let (mut da, mut db) = if positive {
                (
                    delay_min + delay_depth * (1.0 - phase_a),
                    delay_min + delay_depth * (1.0 - phase_b),
                )
            } else {
                (
                    delay_min + delay_depth * phase_a,
                    delay_min + delay_depth * phase_b,
                )
            };
            if da > max_delay {
                da = max_delay;
            }
            if db > max_delay {
                db = max_delay;
            }
            d_a[k] = da;
            d_b[k] = db;

            p_phase += pitch_phase_inc;
            if p_phase >= 1.0 {
                p_phase -= 1.0;
            }
            let nr = p_re * pitch_step_re - p_im * pitch_step_im;
            let ni = p_re * pitch_step_im + p_im * pitch_step_re;
            p_re = nr;
            p_im = ni;
        }
        inv_sqrt_norm(&mut p_re, &mut p_im);

        for ch in 0..ch_count {
            let plane = *audio_planes.add(ch);
            let ring = *rings.add(ch);
            if plane.is_null() || ring.is_null() {
                continue;
            }
            let p = plane.add(base);
            let mut w = w_base;
            for k in 0..n {
                let dry = *p.add(k);
                *ring.add(w) = dry;
                let head_a = read_delayed(ring, mask, w, d_a[k]);
                let head_b = read_delayed(ring, mask, w, d_b[k]);
                let wa = w_a[k];
                let shifted = head_a * wa + head_b * (1.0 - wa);
                *p.add(k) = dry + (shifted - dry) * mix;
                w = (w + 1) & mask;
            }
        }
        w_base = (w_base + n) & mask;
        base += n;
    }

    st.write_idx = w_base as u32;
    st.pitch_phase = p_phase;
    st.pitch_re = p_re;
    st.pitch_im = p_im;
}
