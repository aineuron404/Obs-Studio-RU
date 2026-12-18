// SPDX-License-Identifier: GPL-2.0-or-later
//! Host unit test suite for all `#![no_std]` Rust core modules.
//! Compile & run on host:
//!   rustc --test android/native-tests/rust-core-test.rs -o out/rust-core-test.exe && ./out/rust-core-test.exe

#[path = "../app/src/main/cpp/rust/audio_dsp.rs"]
mod audio_dsp;
#[path = "../app/src/main/cpp/rust/bitstream.rs"]
mod bitstream;
#[path = "../app/src/main/cpp/rust/net_proto.rs"]
mod net_proto;
#[path = "../app/src/main/cpp/rust/usb_proto.rs"]
mod usb_proto;
#[path = "../app/src/main/cpp/rust/ws_codec.rs"]
mod ws_codec;

use audio_dsp::*;
use bitstream::*;
use net_proto::*;
use usb_proto::*;
use ws_codec::*;

fn push_osc_str(buf: &mut Vec<u8>, s: &[u8]) {
    buf.extend_from_slice(s);
    buf.push(0);
    while buf.len() % 4 != 0 {
        buf.push(0);
    }
}

#[test]
fn test_bitstream_h264_and_hevc() {
    unsafe {
        // 4-byte Annex-B start code + AUD (9) + SPS (7) + IDR (5)
        let h264_with_sps = [
            0, 0, 0, 1, 0x09, 0x10,
            0, 0, 0, 1, 0x67, 0x42, 0x00, 0x1E,
            0, 0, 1, 0x65, 0x88, 0x84,
        ];
        assert!(obs_rust_is_annexb_start(h264_with_sps.as_ptr(), h264_with_sps.len()));
        assert!(obs_rust_annexb_has_config_nal(h264_with_sps.as_ptr(), h264_with_sps.len(), false));
        assert!(obs_rust_annexb_is_keyframe(h264_with_sps.as_ptr(), h264_with_sps.len(), false));

        // H.264 IDR without SPS -> must report has_config = false, is_keyframe = true
        let h264_idr_only = [0, 0, 0, 1, 0x65, 0x88, 0x84, 0x00];
        assert!(!obs_rust_annexb_has_config_nal(h264_idr_only.as_ptr(), h264_idr_only.len(), false));
        assert!(obs_rust_annexb_is_keyframe(h264_idr_only.as_ptr(), h264_idr_only.len(), false));

        // H.264 P-frame (NAL type 1)
        let h264_p = [0, 0, 1, 0x41, 0x9A, 0x22];
        assert!(!obs_rust_annexb_has_config_nal(h264_p.as_ptr(), h264_p.len(), false));
        assert!(!obs_rust_annexb_is_keyframe(h264_p.as_ptr(), h264_p.len(), false));

        // HEVC VPS (32 << 1 = 0x40) + IDR_W_RADL (19 << 1 = 0x26)
        let hevc_key = [
            0, 0, 0, 1, 0x40, 0x01, 0x0C,
            0, 0, 0, 1, 0x26, 0x01, 0xAF,
        ];
        assert!(obs_rust_annexb_has_config_nal(hevc_key.as_ptr(), hevc_key.len(), true));
        assert!(obs_rust_annexb_is_keyframe(hevc_key.as_ptr(), hevc_key.len(), true));

        // HEVC CRA (21 << 1 = 0x2A) without VPS/SPS
        let hevc_cra_only = [0, 0, 0, 1, 0x2A, 0x01, 0xAA, 0xBB];
        assert!(!obs_rust_annexb_has_config_nal(hevc_cra_only.as_ptr(), hevc_cra_only.len(), true));
        assert!(obs_rust_annexb_is_keyframe(hevc_cra_only.as_ptr(), hevc_cra_only.len(), true));

        // Non-Annex-B AVCC length prefix
        let avcc = [0, 0, 0, 12, 0x65, 0x88];
        assert!(!obs_rust_is_annexb_start(avcc.as_ptr(), avcc.len()));
        assert!(!obs_rust_is_annexb_start(core::ptr::null(), 10));
    }
}

#[test]
fn test_uvc_payload_and_jpeg_bounds() {
    unsafe {
        // 12-byte UVC header with FID=1, EOF=1, PTS=0x11223344, + 4 bytes payload
        let pkt = [
            12, 0x01 | 0x02 | 0x04,
            0x44, 0x33, 0x22, 0x11,
            0, 0, 0, 0, 0, 0,
            0xFF, 0xD8, 0xFF, 0xE0,
        ];
        let h = obs_rust_uvc_parse_payload_hdr(pkt.as_ptr(), pkt.len(), 32);
        assert_eq!(h.valid, 1);
        assert_eq!(h.fid, 1);
        assert_eq!(h.eof, 1);
        assert_eq!(h.err, 0);
        assert_eq!(h.has_pts, 1);
        assert_eq!(h.pts, 0x1122_3344);
        assert_eq!(h.payload_off, 12);
        assert_eq!(h.payload_len, 4);

        // Error bit set
        let err_pkt = [2, 0x40, 0xAA];
        let h_err = obs_rust_uvc_parse_payload_hdr(err_pkt.as_ptr(), err_pkt.len(), 32);
        assert_eq!(h_err.valid, 1);
        assert_eq!(h_err.err, 1);

        // Out-of-bounds header length rejected
        let bad_pkt = [64, 0x01, 0x00, 0x00];
        assert_eq!(obs_rust_uvc_parse_payload_hdr(bad_pkt.as_ptr(), bad_pkt.len(), 32).valid, 0);

        // MJPEG bounds with leading junk + missing EOI
        let mut jpg = vec![0x00; 10];
        jpg.extend_from_slice(&[0xFF, 0xD8, 0xFF, 0xE0]);
        jpg.extend_from_slice(&[0x55; 80]);
        let jb = obs_rust_uvc_find_jpeg_bounds(jpg.as_ptr(), jpg.len(), 512);
        assert_eq!(jb.valid, 1);
        assert_eq!(jb.offset, 10);
        assert_eq!(jb.len, 84);
        assert_eq!(jb.needs_eoi, 1);

        // Append EOI -> needs_eoi == 0
        jpg.extend_from_slice(&[0xFF, 0xD9]);
        let jb2 = obs_rust_uvc_find_jpeg_bounds(jpg.as_ptr(), jpg.len(), 512);
        assert_eq!(jb2.valid, 1);
        assert_eq!(jb2.needs_eoi, 0);
    }
}

#[test]
fn test_localvocal_downsample_and_vad() {
    unsafe {
        // 48 kHz -> 16 kHz is exact 3:1 decimation.
        // Feed 60 frames (20 output samples) of stereo 0.5 signal into a window of 16 samples.
        let a = vec![0.4_f32; 60];
        let b = vec![0.6_f32; 60];
        let mut out = vec![0.0_f32; 16];
        let mut st = ObsRustLocalVocalState::default();
        let mut ready = false;
        let mut silent = false;

        let consumed = obs_rust_localvocal_downsample(
            a.as_ptr(), b.as_ptr(), 60, 48000, &mut st, out.as_mut_ptr(), 16, &mut ready, &mut silent,
        );
        assert_eq!(consumed, 48); // 16 * 3 exact frames consumed to fill window
        assert!(ready);
        assert!(!silent);
        for &v in &out {
            assert!((v - 0.5).abs() < 1e-5);
        }

        // Consume remaining 12 frames -> 4 output samples queued, not ready yet
        let c2 = obs_rust_localvocal_downsample(
            a[48..].as_ptr(), b[48..].as_ptr(), 12, 48000, &mut st, out.as_mut_ptr(), 16, &mut ready, &mut silent,
        );
        assert_eq!(c2, 12);
        assert!(!ready);
        assert_eq!(st.pos, 4);

        // Silent signal test
        let zero = vec![0.0_f32; 48];
        let mut st_z = ObsRustLocalVocalState::default();
        obs_rust_localvocal_downsample(
            zero.as_ptr(), core::ptr::null(), 48, 48000, &mut st_z, out.as_mut_ptr(), 16, &mut ready, &mut silent,
        );
        assert!(ready);
        assert!(silent);
    }
}

#[test]
fn test_apply_alpha_paired_and_key_odd_width() {
    unsafe {
        // Odd width = 11, height = 2, stride = 48 (4 bytes row padding!)
        let w = 11u32;
        let h = 2u32;
        let stride = 48u32;
        let mut buf = vec![0u8; (stride * h * 2) as usize];
        for y in 0..h as usize {
            for x in 0..w as usize {
                let b_off = y * stride as usize + x * 4;
                let w_off = (y + h as usize) * stride as usize + x * 4;
                if x % 2 == 0 {
                    // Opaque pixel: identical on black and white -> alpha 255
                    buf[b_off..b_off + 4].copy_from_slice(&[100, 150, 200, 255]);
                    buf[w_off..w_off + 4].copy_from_slice(&[100, 150, 200, 255]);
                } else {
                    // Fully transparent pixel: black (0,0,0) on top, white (255,255,255) on bottom -> alpha 0
                    buf[b_off..b_off + 4].copy_from_slice(&[0, 0, 0, 255]);
                    buf[w_off..w_off + 4].copy_from_slice(&[255, 255, 255, 255]);
                }
            }
        }
        obs_rust_apply_alpha(buf.as_mut_ptr(), w, h, stride, true);
        for y in 0..h as usize {
            for x in 0..w as usize {
                let off = y * stride as usize + x * 4;
                let expected = if x % 2 == 0 { 255 } else { 0 };
                assert_eq!(buf[off + 3], expected, "paired alpha mismatch at ({x},{y})");
            }
        }

        // Single-color key mode (0xfffd0201)
        let mut key_buf = vec![0u8; (stride * h) as usize];
        let key_bytes = 0xfffd_0201_u32.to_ne_bytes();
        for x in 0..w as usize {
            let off = x * 4;
            if x % 3 == 0 {
                key_buf[off..off + 4].copy_from_slice(&key_bytes);
            } else {
                key_buf[off..off + 4].copy_from_slice(&[10, 20, 30, 255]);
            }
        }
        obs_rust_apply_alpha(key_buf.as_mut_ptr(), w, h, stride, false);
        for x in 0..w as usize {
            let off = x * 4;
            if x % 3 == 0 {
                assert_eq!(&key_buf[off..off + 4], &[0, 0, 0, 0]);
            } else {
                assert_eq!(&key_buf[off..off + 4], &[10, 20, 30, 255]);
            }
        }
    }
}

#[test]
fn test_vmc_osc_bundle_and_head_euler() {
    unsafe {
        // Build an OSC #bundle containing a Blend/Val (JawOpen = 0.75) + Head bone (identity quat)
        let mut msg1 = Vec::new();
        push_osc_str(&mut msg1, b"/VMC/Ext/Blend/Val");
        push_osc_str(&mut msg1, b",sf");
        push_osc_str(&mut msg1, b"JawOpen");
        msg1.extend_from_slice(&0.75_f32.to_be_bytes());

        let mut msg2 = Vec::new();
        push_osc_str(&mut msg2, b"/VMC/Ext/Bone/Pos");
        push_osc_str(&mut msg2, b",sfffffff");
        push_osc_str(&mut msg2, b"Head");
        for v in [0.0_f32, 1.5, 0.0, 0.0, 0.0, 0.0, 1.0] {
            msg2.extend_from_slice(&v.to_be_bytes());
        }

        // Malicious/invalid identifier should be silently ignored
        let mut msg_bad = Vec::new();
        push_osc_str(&mut msg_bad, b"/VMC/Ext/Blend/Val");
        push_osc_str(&mut msg_bad, b",sf");
        push_osc_str(&mut msg_bad, b"bad\"quote");
        msg_bad.extend_from_slice(&0.5_f32.to_be_bytes());

        let mut bundle = Vec::new();
        push_osc_str(&mut bundle, b"#bundle");
        bundle.extend_from_slice(&[0u8; 8]); // timetag
        for m in [&msg1, &msg_bad, &msg2] {
            bundle.extend_from_slice(&(m.len() as i32).to_be_bytes());
            bundle.extend_from_slice(m);
        }

        let mut evs = [ObsRustVmcEvent::default(); 8];
        let n = obs_rust_parse_vmc_osc(bundle.as_ptr(), bundle.len(), evs.as_mut_ptr(), evs.len());
        assert_eq!(n, 2);
        assert_eq!(evs[0].kind, 1);
        assert_eq!(evs[0].blend_slot, VMC_SLOT_MOUTH_A);
        assert!((evs[0].v0 - 0.75).abs() < 1e-6);
        let name0 = &bundle[evs[0].name_off as usize..(evs[0].name_off + evs[0].name_len) as usize];
        assert_eq!(name0, b"JawOpen");

        assert_eq!(evs[1].kind, 3); // Head with Euler
        assert!((evs[1].v3 - 1.0).abs() < 1e-6); // qw == 1
        assert!(evs[1].v4.abs() < 1e-4 && evs[1].v5.abs() < 1e-4 && evs[1].v6.abs() < 1e-4);
    }
}

#[test]
fn test_ws_header_const_time_and_ptz() {
    unsafe {
        // Constant-time equality
        assert!(obs_rust_const_time_eq(b"secret123".as_ptr(), 9, b"secret123".as_ptr(), 9));
        assert!(!obs_rust_const_time_eq(b"secret123".as_ptr(), 9, b"secret124".as_ptr(), 9));
        assert!(!obs_rust_const_time_eq(b"short".as_ptr(), 5, b"longer".as_ptr(), 6));

        // Valid masked RFC 6455 text frame (len = 5, mask = 0x11223344)
        let hdr = [0x81u8, 0x85, 0x44, 0x33, 0x22, 0x11];
        let r = obs_rust_ws_parse_hdr(hdr.as_ptr(), hdr.len(), 65536, true);
        assert_eq!(r.status, 1);
        assert_eq!(r.opcode, 1);
        assert_eq!(r.fin, 1);
        assert_eq!(r.hdr_len, 6);
        assert_eq!(r.payload_len, 5);
        assert_eq!(r.mask_le, 0x1122_3344);

        // Unmasked client frame rejected
        let unmasked = [0x81u8, 0x05];
        assert_eq!(obs_rust_ws_parse_hdr(unmasked.as_ptr(), unmasked.len(), 65536, true).status, -1);

        // RSV bit set rejected
        let rsv = [0xC1u8, 0x85, 1, 2, 3, 4];
        assert_eq!(obs_rust_ws_parse_hdr(rsv.as_ptr(), rsv.len(), 65536, true).status, -1);

        // Fragmented PING rejected
        let frag_ping = [0x09u8, 0x80, 1, 2, 3, 4];
        assert_eq!(obs_rust_ws_parse_hdr(frag_ping.as_ptr(), frag_ping.len(), 65536, true).status, -1);

        // Masking round-trip
        let mut payload = *b"Hello OBS Android Rust WebSocket Core!";
        let orig = payload;
        obs_rust_ws_mask_inplace(payload.as_mut_ptr(), payload.len(), 0xA55A_1234);
        assert_ne!(payload, orig);
        obs_rust_ws_mask_inplace(payload.as_mut_ptr(), payload.len(), 0xA55A_1234);
        assert_eq!(payload, orig);

        // Pelco-D checksum verification
        let mut pelco = [0u8; 7];
        assert_eq!(obs_rust_ptz_pelco_d_move(1, 1.0, 0.0, 0.0, pelco.as_mut_ptr(), 7), 7);
        assert_eq!(pelco, [0xFF, 0x01, 0x00, 0x02, 0x3F, 0x00, (1 + 2 + 0x3F) as u8]);

        // VISCA UDP 8-byte header wrap
        let visca_cmd = [0x81u8, 0x01, 0x06, 0x04, 0xFF];
        let mut udp = [0u8; 16];
        assert_eq!(obs_rust_ptz_visca_wrap_udp(42, visca_cmd.as_ptr(), visca_cmd.len(), udp.as_mut_ptr(), 16), 13);
        assert_eq!(&udp[0..8], &[0x01, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 42]);
        assert_eq!(&udp[8..13], &visca_cmd);
    }
}
