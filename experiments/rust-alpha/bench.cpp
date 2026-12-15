// SPDX-License-Identifier: GPL-2.0-or-later
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <ctime>
#include <vector>
#include "baseline.inc"
#ifdef TEST_NEON
#include "../../android/app/src/main/cpp/android-alpha.cpp"
#define candidate android_apply_alpha
#else
#define candidate rust_alpha
#endif
extern "C" void rust_alpha(uint8_t *, uint32_t, uint32_t, uint32_t, bool);
static long long now() {
    timespec t{};
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1000000000LL + t.tv_nsec;
}
int main() {
    puts("width,height,paired,round,first,cpp_ns,rust_ns");
    for (bool paired : {false, true}) {
        for (unsigned w : {1u, 37u, 460u, 720u, 1080u}) {
            unsigned h = w < 40 ? 61 : w == 460 ? 720 : w * 16 / 9;
            unsigned pitch = (w * 4 + 63) & ~63u;
            std::vector<uint8_t> data(pitch * h * (paired ? 2 : 1));
            unsigned seed = 98;
            for (auto &v : data) { seed = seed * 1664525u + 1013904223u; v = seed >> 24; }
            if (!paired)
                for (size_t i = 0; i < data.size(); i += 4)
                    if (data[i] < 180) { data[i]=1; data[i+1]=2; data[i+2]=253; data[i+3]=255; }
            auto a = data, b = data;
            cpp_alpha(a.data(), w, h, pitch, paired);
            candidate(b.data(), w, h, pitch, paired);
            if (a != b) { fprintf(stderr, "Mismatch %u %d\n", w, paired); return 1; }
            if (w < 40) continue;
            for (int i = -6; i < 40; ++i) {
                long long times[2];
                for (int j = 0; j < 2; ++j) {
                    int which = (i & 1) ^ j;
                    auto fn = which ? candidate : cpp_alpha;
                    a = data;
                    auto start = now();
                    fn(a.data(), w, h, pitch, paired);
                    times[which] = now() - start;
                    if (a != b) return 2;
                }
                if (i >= 0) printf("%u,%u,%d,%d,%d,%lld,%lld\n", w,h,paired,i,i&1,times[0],times[1]);
            }
        }
    }
}
