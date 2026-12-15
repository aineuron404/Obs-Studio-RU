// SPDX-License-Identifier: GPL-2.0-or-later
#![no_std]
use core::slice;

// Callers supply non-overlapping input and output buffers and a stereo
// ring with 8192 frames, matching the Android AAudio monitor.
#[no_mangle]
pub unsafe extern "C" fn rust_monitor(ring: *const f32, out: *mut f32, pos: u32, frames: usize, gain: f32) {
    let ring = slice::from_raw_parts(ring, 16384);
    let out = slice::from_raw_parts_mut(out, frames * 2);
    for (i, pair) in out.chunks_exact_mut(2).enumerate() {
        let idx = ((pos as usize + i) & 8191) * 2;
        pair[0] = (ring[idx] * gain).clamp(-1.0, 1.0);
        pair[1] = (ring[idx+1] * gain).clamp(-1.0, 1.0);
    }
}

#[no_mangle]
pub unsafe extern "C" fn rust_copy(src: *const u8, dst: *mut u8, pitch: usize, bytes: usize, rows: usize, flip: bool) {
    for y in 0..rows {
        let row = if flip { rows - y - 1 } else { y };
        core::ptr::copy_nonoverlapping(src.add(row * pitch), dst.add(y * bytes), bytes);
    }
}
