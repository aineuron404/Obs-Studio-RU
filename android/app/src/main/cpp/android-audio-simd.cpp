// SPDX-License-Identifier: GPL-2.0-or-later
#include "android-audio-simd.h"
#include <algorithm>
#include <cstdlib>
#include <cmath>
#if defined(__ARM_NEON)
#include <arm_neon.h>
#endif

namespace {
#if defined(__ARM_NEON)
constexpr bool use_neon = true;
#else
constexpr bool use_neon = false;
#endif
template<bool rms, bool neon>
AudioLevels levels(const int16_t *in, int n) {
    int peak = 0, i = 0;
    double energy = 0;
#if defined(__ARM_NEON)
    if constexpr (neon) {
        auto p = vdupq_n_u16(0);
        auto sum = vdupq_n_u64(0);
        for (; i + 8 <= n; i += 8) {
            auto a = vreinterpretq_u16_s16(vabsq_s16(vld1q_s16(in+i)));
            p = vmaxq_u16(a,p);
            if constexpr (rms) {
                auto lo = vget_low_u16(a), hi = vget_high_u16(a);
                sum = vpadalq_u32(sum, vmull_u16(lo,lo));
                sum = vpadalq_u32(sum, vmull_u16(hi,hi));
            }
        }
        peak = vmaxvq_u16(p);
        if constexpr (rms) energy = double(vaddvq_u64(sum)) / 1073741824.0;
    }
#endif
    for (;i<n;i++) {
        peak = std::max(peak,std::abs(int(in[i])));
        if constexpr (rms) {
            const double v = double(in[i])/32768.0;
            energy += v*v;
        }
    }
    return {peak,energy};
}
template<bool neon>
void monitor(const float *ring,float *out,unsigned start,unsigned frames,float gain){
    unsigned i=0;
#if defined(__ARM_NEON)
    if constexpr(neon){
        while(i<frames){
            unsigned offset=(start+i)&(monitor_ring_frames - 1);
            unsigned count=std::min(frames-i,monitor_ring_frames-offset);
            for(;count>=2;count-=2,i+=2,offset+=2){
                auto v=vmulq_n_f32(vld1q_f32(ring+2*offset),gain);
                v=vmaxq_f32(vdupq_n_f32(-1.f),vminq_f32(vdupq_n_f32(1.f),v));
                vst1q_f32(out+2*i,v);
            }
            if(count){
                for(int c=0;c<2;c++)out[2*i+c]=std::clamp(ring[2*offset+c]*gain,-1.f,1.f);
                ++i;
            }
        }
    } else
#endif
    {
        for(;i<frames;i++){
            unsigned idx=((start+i)&(monitor_ring_frames - 1))*2;
            out[2*i]=std::clamp(ring[idx]*gain,-1.f,1.f);
            out[2*i+1]=std::clamp(ring[idx+1]*gain,-1.f,1.f);
        }
    }
}

} // namespace

#ifdef OBS_RUST_LEVELS
extern "C" AudioLevels obs_rust_levels(const int16_t *, int, bool);
#endif
AudioLevels android_audio_levels(const int16_t *in, int n, bool rms)
{
#ifdef OBS_RUST_LEVELS
    return obs_rust_levels(in, n, rms);
#else
    return rms ? levels<true, use_neon>(in,n) : levels<false, use_neon>(in,n);
#endif
}

#ifdef OBS_RUST_MEDIA
static_assert(monitor_ring_frames == 8192, "Keep in sync with media.rs");
extern "C" {
void obs_rust_read(const float *, float *, unsigned, unsigned, float);
void obs_rust_write(float *ring, const float *l, const float *r, unsigned start, unsigned frames);
float obs_rust_peak(const float *samples, unsigned frames);
void obs_rust_rgba(uint8_t *dst, const uint8_t *yp, const uint8_t *up, const uint8_t *vp,
                         unsigned width, unsigned us, unsigned vs, unsigned flags);
}
#endif

void android_monitor_read(const float *ring, float *out, unsigned start, unsigned frames, float gain)
{
#ifdef OBS_RUST_MEDIA
    obs_rust_read(ring, out, start, frames, gain);
#else
    monitor<use_neon>(ring,out,start,frames,gain);
#endif
}

void android_monitor_write(float *ring, const float *l, const float *r, unsigned start, unsigned frames)
{
#ifdef OBS_RUST_MEDIA
    obs_rust_write(ring, l, r, start, frames);
#else
    for (unsigned i = 0; i < frames; ++i) {
        const unsigned idx = ((start + i) & (monitor_ring_frames - 1)) * 2;
        ring[idx] = l[i];
        ring[idx+1] = r[i];
    }
#endif
}

float android_mix_peak(const float *samples, unsigned frames)
{
#ifdef OBS_RUST_MEDIA
    return obs_rust_peak(samples, frames);
#else
    float peak = 0;
    for (size_t i = 0; i < size_t(frames) * 2; ++i)
        peak = std::max(peak, std::fabs(samples[i]));
    return peak;
#endif
}

void android_mix_mono(float *out, const float *l, const float *r, unsigned frames)
{
    // Keep the measured faster C++ path for mono VST inputs.
    for (unsigned i = 0; i < frames; ++i)
        out[i] = 0.5f * (l[i] + r[i]);
}

void android_camera_rgba(uint8_t *dst, const uint8_t *yp, const uint8_t *up, const uint8_t *vp,
                         unsigned width, unsigned us, unsigned vs, unsigned flags)
{
#ifdef OBS_RUST_MEDIA
    obs_rust_rgba(dst, yp, up, vp, width, us, vs, flags);
#else
    const bool full_range = flags & 1, rec709 = flags & 2;
    const float kr = rec709 ? 1.5748f : 1.402f;
    const float kgu = rec709 ? 0.187324f : 0.344136f;
    const float kgv = rec709 ? 0.468124f : 0.714136f;
    const float kb = rec709 ? 1.8556f : 1.772f;
    const float y_off = full_range ? 0.0f : 16.0f;
    const float y_sc = full_range ? 1.0f : (255.0f / 219.0f);
    const float uv_sc = full_range ? 1.0f : (255.0f / 224.0f);
    for (unsigned col = 0; col < width; ++col) {
        const float yv = (float(yp[col]) - y_off) * y_sc;
        const float uv = (float(up[(col / 2) * size_t(us)]) - 128.0f) * uv_sc;
        const float vv = (float(vp[(col / 2) * size_t(vs)]) - 128.0f) * uv_sc;
        dst[col * 4 + 0] = uint8_t(std::clamp(int(yv + kr * vv), 0, 255));
        dst[col * 4 + 1] = uint8_t(std::clamp(int(yv - kgu * uv - kgv * vv), 0, 255));
        dst[col * 4 + 2] = uint8_t(std::clamp(int(yv + kb * uv), 0, 255));
        dst[col * 4 + 3] = 255;
    }
#endif
}
