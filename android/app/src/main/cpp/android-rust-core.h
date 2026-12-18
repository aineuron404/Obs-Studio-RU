// SPDX-License-Identifier: GPL-2.0-or-later
#pragma once
#include <cstddef>
#include <cstdint>

extern "C" {

// ---------------------------------------------------------------------------
// 1. Voice Modulator DSP (ARM64 NEON, zero-alloc, complex phasor oscillator)
// ---------------------------------------------------------------------------
struct ObsRustVoiceState {
    uint32_t write_idx;
    float pitch_phase;
    float pitch_re;
    float pitch_im;
    float robot_re;
    float robot_im;
};

void obs_rust_voice_mod_process(
    float *const *rings,
    uint32_t ring_mask,
    ObsRustVoiceState *state,
    float *const *audio_planes,
    uint32_t channels,
    uint32_t frames,
    int32_t mode,          // 0 = Pitch, 1 = Robot
    float mix,
    float semitones,
    float delay_min,
    float delay_depth,
    float pitch_phase_inc,
    float pitch_step_re,
    float pitch_step_im,
    float robot_step_re,
    float robot_step_im);

// ---------------------------------------------------------------------------
// 2. Unified O(1) Contiguous GOP-Aligned Packet Ring Buffer + Annex-B Splitter
// ---------------------------------------------------------------------------
struct ObsRustRing;

struct ObsRustRingStats {
    size_t packet_count;
    size_t total_bytes;
    int64_t duration_us;
    int64_t latest_video_pts_us;
    uint32_t gop_count;
};

struct ObsRustSnapPacket {
    size_t offset;
    uint32_t size;
    uint32_t flags; // bit 0 = is_audio, bit 1 = keyframe
    int64_t pts_us;
    int64_t dts_us;
    int32_t tb_num;
    int32_t tb_den;
    int32_t track;
};

struct ObsRustSnapshot {
    uint8_t *payload;
    size_t payload_bytes;
    ObsRustSnapPacket *packets;
    size_t packet_count;
};

ObsRustRing *obs_rust_ring_create(size_t max_bytes, size_t max_packets, int64_t max_duration_us);
void obs_rust_ring_destroy(ObsRustRing *ring);
void obs_rust_ring_clear(ObsRustRing *ring);
void obs_rust_ring_set_limits(ObsRustRing *ring, size_t max_bytes, int64_t max_duration_us);
bool obs_rust_ring_push(
    ObsRustRing *ring,
    const uint8_t *data,
    size_t len,
    int64_t pts_us,
    int64_t dts_us,
    int32_t tb_num,
    int32_t tb_den,
    int32_t track,
    bool is_audio,
    bool keyframe);
ObsRustRingStats obs_rust_ring_stats(const ObsRustRing *ring);
bool obs_rust_ring_snapshot(const ObsRustRing *ring, int64_t clip_duration_us, ObsRustSnapshot *out);
void obs_rust_snapshot_free(ObsRustSnapshot *snap);

struct ObsRustAnnexBSplit {
    size_t sps_off;
    size_t sps_len;
    size_t pps_off;
    size_t pps_len;
};
ObsRustAnnexBSplit obs_rust_split_annexb_csd(const uint8_t *csd, size_t len);

// ---------------------------------------------------------------------------
// 3. WebSocket RFC 6455 Masking (NEON) + Base64 + JSON Image Extractor + OSC
// ---------------------------------------------------------------------------
void obs_rust_ws_mask_inplace(uint8_t *data, size_t len, uint32_t mask_le);
intptr_t obs_rust_base64_decode(const uint8_t *src, size_t src_len, uint8_t *dst, size_t dst_cap);
intptr_t obs_rust_extract_json_image_b64(const uint8_t *json, size_t json_len, uint8_t *dst, size_t dst_cap);

// ---------------------------------------------------------------------------
// 4. Safe USB UVC Descriptor & PTP Container / JPEG SOI Parser
// ---------------------------------------------------------------------------
struct ObsRustUvcFrame {
    uint8_t format_index;
    uint8_t frame_index;
    uint8_t pix_fmt; // 0=MJPEG, 1=YUY2, 2=UYVY, 3=NV12, 4=I420, 5=H264, 6=HEVC
    uint8_t _pad;
    uint16_t width;
    uint16_t height;
    uint32_t frame_interval;
    uint32_t max_frame_bytes;
};

struct ObsRustUvcAlt {
    uint8_t alt_setting;
    uint8_t endpoint;
    uint8_t is_iso;
    uint8_t is_superspeed;
    uint32_t max_packet_size;
    uint32_t raw_packet_size;
};

struct ObsRustUvcParseResult {
    int32_t valid;
    int32_t vs_interface;
    uint16_t bcd_uvc;
    uint16_t _pad;
    uint32_t clock_frequency;
    uint32_t frame_count;
    uint32_t alt_count;
    uint32_t chosen_frame_idx;
};

ObsRustUvcParseResult obs_rust_uvc_parse_descriptors(
    const uint8_t *desc,
    size_t len,
    int32_t target_height,
    ObsRustUvcFrame *out_frames,
    uint32_t max_frames,
    ObsRustUvcAlt *out_alts,
    uint32_t max_alts);

intptr_t obs_rust_ptp_find_jpeg_soi(const uint8_t *data, size_t len, size_t max_scan);
bool obs_rust_ptp_decode_header(
    const uint8_t *buf,
    size_t len,
    uint32_t *out_total,
    uint16_t *out_type,
    uint16_t *out_code);
size_t obs_rust_ptp_encode_cmd(
    uint8_t *dst,
    size_t cap,
    uint16_t opcode,
    uint32_t tx_id,
    const uint32_t *params,
    size_t param_count);

// ---------------------------------------------------------------------------
// 5. Native Rust SRTLA v2 Bonding Router (zero-GC poll + android_setsocknetwork)
// ---------------------------------------------------------------------------
struct ObsRustSrtla;

ObsRustSrtla *obs_rust_srtla_create();
int32_t obs_rust_srtla_port(const ObsRustSrtla *s);
int32_t obs_rust_srtla_active_paths(const ObsRustSrtla *s);
bool obs_rust_srtla_set_route(
    ObsRustSrtla *s,
    int32_t index,
    int64_t net_handle,
    const uint8_t *ip_bytes,
    size_t ip_len, // 4 = IPv4, 16 = IPv6, 0 = clear route
    uint16_t port);
void obs_rust_srtla_destroy(ObsRustSrtla *s);

} // extern "C"
