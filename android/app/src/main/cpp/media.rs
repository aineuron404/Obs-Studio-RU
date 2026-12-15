// SPDX-License-Identifier: GPL-2.0-or-later
use core::arch::aarch64::*;

// Only touch the frames reserved by the C++ SPSC producer or consumer.
// The other thread can access the rest of the ring concurrently.
const RING: usize = 8192;

#[no_mangle]
pub unsafe extern "C" fn obs_rust_write(ring: *mut f32, mut l: *const f32, mut r: *const f32,
                                         start: u32, frames: u32) {
    let mut pos = start as usize & (RING - 1);
    let mut left = frames as usize;
    while left > 0 {
        let mut n = left.min(RING - pos);
        left -= n;
        let mut dst = ring.add(2 * pos);
        while n >= 4 {
            vst2q_f32(dst, float32x4x2_t(vld1q_f32(l), vld1q_f32(r)));
            l = l.add(4);
            r = r.add(4);
            dst = dst.add(8);
            n -= 4;
        }
        for i in 0..n {
            *dst.add(i*2) = *l.add(i);
            *dst.add(i*2+1) = *r.add(i);
        }
        l = l.add(n);
        r = r.add(n);
        pos = 0;
    }
}

#[no_mangle]
pub unsafe extern "C" fn obs_rust_read(ring: *const f32, mut out: *mut f32, start: u32,
                                        frames: u32, gain: f32) {
    let mut pos = start as usize & (RING - 1);
    let mut left = frames as usize;
    while left > 0 {
        let mut n = left.min(RING - pos);
        left -= n;
        let mut src = ring.add(2 * pos);
        while n >= 2 {
            let v = vmulq_n_f32(vld1q_f32(src), gain);
            vst1q_f32(out, vmaxq_f32(vdupq_n_f32(-1.), vminq_f32(vdupq_n_f32(1.), v)));
            src = src.add(4);
            out = out.add(4);
            n -= 2;
        }
        if n != 0 {
            *out = (*src * gain).clamp(-1., 1.);
            *out.add(1) = (*src.add(1) * gain).clamp(-1., 1.);
            out = out.add(2);
        }
        pos = 0;
    }
}

// One interleaved stereo block. Ignore NaNs like std::max(peak, abs(sample)).
#[no_mangle]
pub unsafe extern "C" fn obs_rust_peak(mut src: *const f32, frames: u32) -> f32 {
    let mut n = frames as usize * 2;
    let mut peak = vdupq_n_f32(0.);
    while n >= 4 {
        let x = vabsq_f32(vld1q_f32(src));
        peak = vmaxq_f32(peak, vbslq_f32(vceqq_f32(x,x), x, vdupq_n_f32(0.)));
        src = src.add(4);
        n -= 4;
    }
    let mut result = vmaxvq_f32(peak);
    for i in 0..n { result = result.max((*src.add(i)).abs()); }
    result
}

// The JNI caller checks plane capacities, positive strides and even width.
// Read only the two chroma samples needed, including on tightly cropped rows.
#[no_mangle]
pub unsafe extern "C" fn obs_rust_rgba(dst: *mut u8, y: *const u8, u: *const u8, v: *const u8,
                                       width: u32, us: u32, vs: u32, flags: u32) {
    let full = flags & 1 != 0;
    let (kr, gu, gv, kb) = if flags & 2 != 0 {
        (1.5748, 0.187324, 0.468124, 1.8556)
    } else {
        (1.402, 0.344136, 0.714136, 1.772)
    };
    let (off, ys, cs) = if full { (0., 1., 1.) } else { (16., 255./219., 255./224.) };
    let mut i = 0usize;
    while i < width as usize {
        let j = (i+2).min(width as usize - 2);
        let chroma = |p: *const u8, stride: u32| {
            let a = *p.add(i/2 * stride as usize) as f32;
            let b = *p.add(j/2 * stride as usize) as f32;
            vmulq_n_f32(vsubq_f32(vld1q_f32([a,a,b,b].as_ptr()), vdupq_n_f32(128.)), cs)
        };
        let cb = chroma(u, us);
        let cr = chroma(v, vs);
        let lum = [*y.add(i) as f32, *y.add(i+1) as f32, *y.add(j) as f32, *y.add(j+1) as f32];
        let yy = vmulq_n_f32(vsubq_f32(vld1q_f32(lum.as_ptr()), vdupq_n_f32(off)), ys);
        let byte = |x| vminq_u32(vcvtq_u32_f32(x), vdupq_n_u32(255));
        let red = byte(vfmaq_n_f32(yy, cr, kr));
        let green = byte(vfmsq_n_f32(vfmsq_n_f32(yy, cb, gu), cr, gv));
        let blue = byte(vfmaq_n_f32(yy, cb, kb));
        let rg = vorrq_u32(red, vshlq_n_u32::<8>(green));
        let ba = vorrq_u32(vshlq_n_u32::<16>(blue), vdupq_n_u32(0xff000000));
        let pixels = vreinterpretq_u8_u32(vorrq_u32(rg, ba));
        if j == i { vst1_u8(dst.add(i*4), vget_low_u8(pixels)); }
        else { vst1q_u8(dst.add(i*4), pixels); }
        i += 4;
    }
}
