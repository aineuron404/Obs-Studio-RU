// SPDX-License-Identifier: GPL-2.0-or-later
#![no_std]
#![allow(clippy::missing_safety_doc)]

mod audio_dsp;
mod bitstream;
mod net_proto;
mod ringbuf;
mod srtla_native;
mod usb_proto;
mod voice_modulator;
mod ws_codec;

#[panic_handler]
fn obs_rust_panic(_info: &core::panic::PanicInfo) -> ! {
    extern "C" {
        fn abort() -> !;
    }
    unsafe { abort() }
}

#[no_mangle]
pub extern "C" fn rust_eh_personality() {}
