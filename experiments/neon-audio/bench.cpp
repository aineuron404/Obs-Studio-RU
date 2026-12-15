// SPDX-License-Identifier: GPL-2.0-or-later
#include <arm_neon.h>
#include <algorithm>
#include <array>
#include <cstdio>
#include <ctime>
#include <cstdint>
#include <cstdlib>
#include <cmath>

struct Levels { int peak; double energy; };
template<bool rms, bool neon>
__attribute__((noinline)) Levels levels(const int16_t *in, int n) {
    int peak = 0, i = 0;
    double energy = 0;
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
    for (;i<n;i++) {
        peak = std::max(peak,std::abs(int(in[i])));
        if constexpr (rms) {
            const double v = double(in[i])/32768.0;
            energy += v*v;
        }
    }
    return {peak,energy};
}
uint64_t now() {
    timespec t{};
    clock_gettime(CLOCK_MONOTONIC,&t);
    return t.tv_sec*1000000000ULL+t.tv_nsec;
}
template<bool rms> void bench(const int16_t *src, int n) {
    std::array<double,40> times[2];
    for(int r=-4;r<40;r++) {
        for(int j=0;j<2;j++) {
            int k = (r&1)^j;
            auto fn = k ? levels<rms,true> : levels<rms,false>;
            auto t = now();
            for(int a=0;a<512;a++) {
                auto result = fn(src,n);
                asm volatile("" : : "r"(result.peak),"w"(result.energy) : "memory");
            }
            auto elapsed = now()-t;
            if(r>=0) times[k][r] = elapsed/512.0;
        }
    }
    for(auto &v : times) std::sort(v.begin(),v.end());
    printf("%s,%d,%.2f,%.2f\n",rms?"peak_energy":"peak",n,
        (times[0][19]+times[0][20])/2,(times[1][19]+times[1][20])/2);
}
template<bool neon>
__attribute__((noinline)) void monitor(const float *ring,float *out,unsigned start,unsigned frames,float gain){
    unsigned i=0;
    if constexpr(neon){
        while(i<frames){
            unsigned offset=(start+i)&8191u;
            unsigned count=std::min(frames-i,8192u-offset);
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
    }else{
        for(;i<frames;i++){
            unsigned idx=((start+i)&8191u)*2;
            out[2*i]=std::clamp(ring[idx]*gain,-1.f,1.f);
            out[2*i+1]=std::clamp(ring[idx+1]*gain,-1.f,1.f);
        }
    }
}
int main(){
    int16_t samples[2048]{};
    for(int test=0;test<4;test++) {
        for(auto &v:samples) v=test==0?0:test==1?int16_t(rand()):test==2?32767:-32768;
        for(int n=0;n<=2048;n+=n<17?1:13) {
            auto a=levels<true,false>(samples,n), b=levels<true,true>(samples,n);
            if(a.energy!=b.energy||a.peak!=b.peak||a.peak!=levels<false,true>(samples,n).peak) return 1;
        }
    }
    for(auto &v:samples) v=int16_t(rand());
    puts("operation,samples,cpp_ns,neon_ns");
    for(int n:{192,480,960,2048}) { bench<false>(samples,n); bench<true>(samples,n); }
    float ring[16384];
    for(auto &v:ring)v=float(rand()%4001-2000)*.001f;
    std::array<float,2048> a{},b{};
    for(auto n:{192,1024}){
        std::array<double,40> times[2];
        for(int r=-4;r<40;r++){
            for(int j=0;j<2;j++){
                int k=(r&1)^j;
                auto fn=k?monitor<true>:monitor<false>;
                auto t=now();
                for(int i=0;i<256;i++){
                    fn(ring,k?b.data():a.data(),8171,n,.85f);
                    asm volatile("" ::: "memory");
                }
                auto elapsed=now()-t;
                if(r>=0)times[k][r]=elapsed/256.0;
            }
            if(a!=b)return 2;
        }
        for(auto &v:times)std::sort(v.begin(),v.end());
        printf("monitor_stereo_frames,%d,%.2f,%.2f\n",n,(times[0][19]+times[0][20])/2,(times[1][19]+times[1][20])/2);
    }
}
