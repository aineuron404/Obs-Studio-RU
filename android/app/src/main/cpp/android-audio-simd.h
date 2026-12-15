// SPDX-License-Identifier: GPL-2.0-or-later
#pragma once
#include <cstdint>
constexpr unsigned monitor_ring_frames = 8192;
struct AudioLevels { int peak; double energy; };
AudioLevels android_audio_levels(const int16_t *in, int n, bool rms);
void android_monitor_read(const float *ring, float *out, unsigned start, unsigned frames, float gain);
extern "C" {
void android_monitor_write(float *ring, const float *l, const float *r, unsigned start, unsigned frames);
float android_mix_peak(const float *samples, unsigned frames);
void android_mix_mono(float *out, const float *l, const float *r, unsigned frames);
void android_camera_rgba(uint8_t *dst, const uint8_t *yp, const uint8_t *up, const uint8_t *vp,
                         unsigned width, unsigned us, unsigned vs, unsigned flags);
}
