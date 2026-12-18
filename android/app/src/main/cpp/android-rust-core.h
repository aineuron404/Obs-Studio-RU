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

// ---------------------------------------------------------------------------
// 6. H.264 / HEVC Annex-B Bitstream Inspector (zero-alloc, slice-safe)
// ---------------------------------------------------------------------------
bool obs_rust_is_annexb_start(const uint8_t *data, size_t len);
bool obs_rust_annexb_has_config_nal(const uint8_t *data, size_t len, bool is_hevc);
bool obs_rust_annexb_is_keyframe(const uint8_t *data, size_t len, bool is_hevc);
size_t obs_rust_find_next_start_code(const uint8_t *data, size_t len, size_t from, size_t *out_sc_len);

// ---------------------------------------------------------------------------
// 7. UVC ISO/Bulk Payload Header Parser & MJPEG SOI/EOI Bounds Scanner
// ---------------------------------------------------------------------------
struct ObsRustUvcPayloadHdr {
    uint8_t valid;
    uint8_t fid;
    uint8_t eof;
    uint8_t err;
    uint8_t has_pts;
    uint8_t hdr_len;
    uint16_t _pad;
    uint32_t pts;
    size_t payload_off;
    size_t payload_len;
};

ObsRustUvcPayloadHdr obs_rust_uvc_parse_payload_hdr(const uint8_t *pkt, size_t len, size_t max_hdr_len);

struct ObsRustJpegBounds {
    uint8_t valid;
    uint8_t needs_eoi;
    uint16_t _pad;
    size_t offset;
    size_t len;
};

ObsRustJpegBounds obs_rust_uvc_find_jpeg_bounds(const uint8_t *data, size_t len, size_t max_scan);

// ---------------------------------------------------------------------------
// 8. Audio & Pixel DSP (LocalVocal 16 kHz Downsampler/VAD + NEON HTML Alpha)
// ---------------------------------------------------------------------------
struct ObsRustLocalVocalState {
    uint32_t pos;
    uint32_t phase;
    uint32_t count;
    float sum;
    float energy;
};

uint32_t obs_rust_localvocal_downsample(
    const float *a,
    const float *b,
    uint32_t frames,
    uint32_t rate,
    ObsRustLocalVocalState *state,
    float *out_buf,
    uint32_t window,
    bool *out_ready,
    bool *out_silent);

void obs_rust_apply_alpha(uint8_t *pixels, uint32_t width, uint32_t height, uint32_t stride, bool paired);

// ---------------------------------------------------------------------------
// 9. VMC/OSC UDP Parser, Constant-Time Auth, RFC 6455 WS Header, PTZ Binary
// ---------------------------------------------------------------------------
struct ObsRustVmcEvent {
    uint8_t kind;        // 1 = BlendVal, 2 = BonePos, 3 = Head BonePos (+ Euler deg)
    uint8_t blend_slot;  // 1..=11 fast slot ID, 0 = custom blendshape only
    uint16_t _pad;
    uint32_t name_off;
    uint32_t name_len;
    float v0;
    float v1;
    float v2;
    float v3;
    float v4;
    float v5;
    float v6;
};

size_t obs_rust_parse_vmc_osc(const uint8_t *data, size_t len, ObsRustVmcEvent *out_events, size_t max_events);
bool obs_rust_const_time_eq(const uint8_t *a, size_t a_len, const uint8_t *b, size_t b_len);

struct ObsRustWsHeader {
    int32_t status; // 1 = valid, 0 = need more bytes, -1 = protocol error
    uint8_t opcode;
    uint8_t fin;
    uint8_t masked;
    uint8_t hdr_len;
    uint32_t mask_le;
    uint64_t payload_len;
};

ObsRustWsHeader obs_rust_ws_parse_hdr(const uint8_t *buf, size_t len, uint64_t max_payload, bool require_masked);

size_t obs_rust_ptz_pelco_d(int32_t addr, uint8_t cmd1, uint8_t cmd2, uint8_t d1, uint8_t d2, uint8_t *dst, size_t cap);
size_t obs_rust_ptz_pelco_d_move(int32_t addr, float pan, float tilt, float zoom, uint8_t *dst, size_t cap);
size_t obs_rust_ptz_visca_wrap_udp(uint32_t seq, const uint8_t *payload, size_t payload_len, uint8_t *dst, size_t cap);

} // extern "C"
