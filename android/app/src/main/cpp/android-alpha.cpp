// SPDX-License-Identifier: GPL-2.0-or-later
#include <algorithm>
#include <cstdint>
#include <cstring>
#if defined(OBS_RUST_CORE) && !defined(OBS_ALPHA_SCALAR)
#include "android-rust-core.h"
#endif
#if defined(__ARM_NEON) && !defined(OBS_ALPHA_SCALAR)
#include <arm_neon.h>
#endif

// Paired HTML bitmaps contain two vertically stacked renders on black and
// white. Live pages use one render with a reserved background color.
void android_apply_alpha(uint8_t *pixels, uint32_t width, uint32_t height, uint32_t stride, bool paired)
{
#if defined(OBS_RUST_CORE) && !defined(OBS_ALPHA_SCALAR)
    obs_rust_apply_alpha(pixels, width, height, stride, paired);
    return;
#else
    for (uint32_t y = 0; y < height; ++y) {
        auto *row = pixels + size_t(y) * stride;
        uint32_t x = 0;
        if (paired) {
            const auto *white = row + size_t(height) * stride;
#if defined(__ARM_NEON) && !defined(OBS_ALPHA_SCALAR)
            for (; x + 8 <= width; x += 8) {
                const auto a = vld4_u8(white + 4*x);
                auto b = vld4_u8(row + 4*x);
                auto sum = [](uint8x8x4_t c) {
                    return vaddw_u8(vaddl_u8(c.val[0], c.val[1]), c.val[2]);
                };
                const auto n = vaddq_u16(vqsubq_u16(sum(a), sum(b)), vdupq_n_u16(1));
                // floor(n / 3) = (n * 43691) >> 17 for n in [1, 766].
                auto high = [](uint16x4_t v) { return vshrn_n_u32(vmull_n_u16(v, 43691), 16); };
                const auto q = vcombine_u16(high(vget_low_u16(n)), high(vget_high_u16(n)));
                b.val[3] = vmvn_u8(vshrn_n_u16(q, 1));
                vst4_u8(row + 4*x, b);
            }
#endif
            for (; x < width; ++x) {
                const auto i = x * 4;
                const int delta = int(white[i]) - row[i] + int(white[i+1]) - row[i+1] + int(white[i+2]) - row[i+2];
                row[i+3] = uint8_t(255 - std::max(0, (delta + 1) / 3));
            }
        } else {
            constexpr uint32_t key = 0xfffd0201u;
#if defined(__ARM_NEON) && !defined(OBS_ALPHA_SCALAR)
            for (; x + 4 <= width; x += 4) {
                auto *ptr = row + 4*x;
                const auto v = vreinterpretq_u32_u8(vld1q_u8(ptr));
                vst1q_u8(ptr, vreinterpretq_u8_u32(vbicq_u32(v, vceqq_u32(v, vdupq_n_u32(key)))));
            }
#endif
            for (; x < width; ++x) {
                uint32_t pixel;
                std::memcpy(&pixel, row + 4*x, 4);
                if (pixel == key) std::memset(row + 4*x, 0, 4);
            }
        }
    }
#endif
}
