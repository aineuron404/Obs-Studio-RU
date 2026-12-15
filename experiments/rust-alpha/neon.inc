// SPDX-License-Identifier: GPL-2.0-or-later
#include <arm_neon.h>
__attribute__((noinline)) void neon_alpha(uint8_t *p, unsigned w, unsigned h, unsigned pitch, bool paired) {
    for (unsigned y = 0; y < h; ++y) {
        auto *row = p + size_t(y) * pitch;
        unsigned x = 0;
        if (paired) {
            const auto *white = row + size_t(h) * pitch;
            for (; x + 8 <= w; x += 8) {
                auto a = vld4_u8(white + 4*x), b = vld4_u8(row + 4*x);
                auto sum = [](uint8x8x4_t c) {
                    return vaddw_u8(vaddl_u8(c.val[0], c.val[1]), c.val[2]);
                };
                auto delta = vqsubq_u16(sum(a), sum(b));
                // floor((delta + 1)/3) for 0..765 using rounded reciprocal.
                auto div3 = [](uint16x4_t v) {
                    return vshrn_n_u32(vmull_n_u16(v, 43691), 16);
                };
                auto n = vaddq_u16(delta, vdupq_n_u16(1));
                b.val[3] = vmvn_u8(vshrn_n_u16(vcombine_u16(div3(vget_low_u16(n)), div3(vget_high_u16(n))), 1));
                vst4_u8(row + 4*x, b);
            }
        } else {
            for (; x + 4 <= w; x += 4) {
                auto *ptr = reinterpret_cast<uint32_t *>(row + x*4);
                auto v = vld1q_u32(ptr);
                vst1q_u32(ptr, vbicq_u32(v, vceqq_u32(v, vdupq_n_u32(0xfffd0201u))));
            }
        }
        if (x < w) {
            auto *tail = row + x*4;
            if (!paired) cpp_alpha(tail, w-x, 1, pitch, false);
            else cpp_alpha(tail, w-x, 1, pitch*h, true);
        }
    }
}
