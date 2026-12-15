// SPDX-License-Identifier: GPL-2.0-or-later
#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <ctime>
#include <vector>
extern "C" void rust_monitor(const float*,float*,uint32_t,size_t,float);
extern "C" void rust_copy(const uint8_t*,uint8_t*,size_t,size_t,size_t,bool);
__attribute__((noinline)) void cpp_monitor(const float* ring,float* out,uint32_t pos,size_t frames,float gain) {
    for(uint32_t i=0;i<frames;i++) {
        auto idx=((pos+i)&8191u)*2;
        out[2*i]=std::clamp(ring[idx]*gain,-1.f,1.f);
        out[2*i+1]=std::clamp(ring[idx+1]*gain,-1.f,1.f);
    }
}
__attribute__((noinline)) void cpp_copy(const uint8_t* src,uint8_t* dst,size_t pitch,size_t bytes,size_t rows,bool flip) {
    for(uint32_t y=0;y<rows;y++)
        std::memcpy(dst+y*bytes,src+(flip? rows-y-1:y)*pitch,bytes);
}
static uint64_t now() {
    timespec t{};
    clock_gettime(CLOCK_MONOTONIC,&t);
    return t.tv_sec*1000000000ULL+t.tv_nsec;
}
template<typename F> void measure(const char* name,int size,int batch,F run) {
    for(int i=-8;i<60;i++){
        double ns[2];
        for(int j=0;j<2;j++){
            int k=(i&1)^j;
            auto start=now();
            for(int it=0;it<batch;it++){
                run(k);
                asm volatile("" ::: "memory");
            }
            ns[k]=double(now()-start)/batch;
        }
        if(i>=0) printf("%s,%d,%d,%.3f,%.3f\n",name,size,i,ns[0],ns[1]);
    }
}
int main(){
    puts("component,size,round,cpp_ns,rust_ns");
    std::array<float,16384> ring{};
    for(auto& v:ring) v=float(rand()%4001-2000)*0.001f;
    for(int frames:{192,1024}){
        std::vector<float> a(frames*2),b(a);
        auto call=[&](int k){(k?rust_monitor:cpp_monitor)(ring.data(),k?b.data():a.data(),8171,frames,0.85f);};
        call(0);call(1);
        if(memcmp(a.data(),b.data(),a.size()*sizeof(float)))return 1;
        measure("monitor",frames,500,call);
    }
    for(bool flip:{false,true}){
        int bytes=720*4, pitch=bytes+64, rows=1280;
        std::vector<uint8_t> src(pitch*rows),a(bytes*rows),b(a);
        for(auto& v:src)v=rand()&255;
        auto call=[&](int k){(k?rust_copy:cpp_copy)(src.data(),k?b.data():a.data(),pitch,bytes,rows,flip);};
        call(0);call(1);
        if(a!=b)return 2;
        measure(flip?"flip":"copy",rows,1,call);
    }
}
