// SPDX-License-Identifier: GPL-2.0-or-later
#include "android-audio-simd.h"
#include <algorithm>
#include <cstdio>
#include <ctime>
#include <sched.h>
#include <cstdlib>
#include <cstring>
AudioLevels rust_levels(const int16_t *,int,bool);
void rust_read(const float *,float *,unsigned,unsigned,float);
extern "C" {
void rust_write(float *,const float *,const float *,unsigned,unsigned);
void cpp_mono_control(float *,const float *,const float *,unsigned);
float rust_peak(const float *,unsigned);
void rust_rgba(uint8_t *,const uint8_t *,const uint8_t *,const uint8_t *,unsigned,unsigned,unsigned,unsigned);
}
static float ring[16384],l[2048],r[2048],out[2048];
static int16_t pcm[1024];
static uint8_t dst[7680],y[1920],uv[1920];
static volatile float sink;
static long long ns(){
    timespec t;
    clock_gettime(CLOCK_THREAD_CPUTIME_ID,&t);
    return t.tv_sec*1000000000LL+t.tv_nsec;
}
template<class F> void measure(const char* name,int n,F f){
    for(int j=-2;j<16;j++){
        double times[2];
        for(int k=0;k<2;k++){
            bool rust=(j+k)&1;
            auto start=ns();
            for(int i=0;i<n;i++) f(rust);
            times[rust]=double(ns()-start)/n;
        }
        if(j>=0) printf("%s,%d,%.3f,%.3f\n",name,j,times[0],times[1]);
    }
}
int main(int argc, char **argv){
    cpu_set_t cpus;
    int core=argc>1?atoi(argv[1]):3;
    if(core<0 || core>=CPU_SETSIZE)return 2;
    CPU_ZERO(&cpus); CPU_SET(core,&cpus);
    if(sched_setaffinity(0,sizeof(cpus),&cpus))return 1;
    for(int i=0;i<2048;i++){
        l[i]=(rand()%4096-2048)/1024.f;
        r[i]=(rand()%4096-2048)/1024.f;
        pcm[i%1024]=rand();
        y[i%1920]=rand(); uv[i%1920]=rand();
    }
    puts("function,round,cpp_ns,rust_ns");
    for(bool rms:{false,true})
        measure(rms?"rms":"pcm",20000,[&](bool a){auto b=(a?rust_levels:android_audio_levels)(pcm,1024,rms);sink=b.peak+b.energy;});
    measure("write",10000,[](bool a){(a?rust_write:android_monitor_write)(ring,l,r,7901,1024);});
    measure("read",10000,[](bool a){(a?rust_read:android_monitor_read)(ring,out,7901,1024,0.75f);});
    measure("peak",10000,[](bool a){sink=(a?rust_peak:android_mix_peak)(l,1024);});
    measure("mono_cpp_control",10000,[](bool a){(a?cpp_mono_control:android_mix_mono)(out,l,r,1024);});
    measure("rgba",500,[](bool a){(a?rust_rgba:android_camera_rgba)(dst,y,uv,uv+1,1920,2,2,2);});
}
