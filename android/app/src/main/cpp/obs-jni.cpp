#include "android-session-gate.h"
#include "mobile-reconnect.h"
// SPDX-License-Identifier: GPL-2.0-or-later
#include <jni.h>
#include <obs.h>
#include <util/platform-android.h>
#include <android/log.h>
#include <signal.h>
#include <mutex>
#include <string>

extern "C" JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM *, void *)
{
    // Protect standalone Flutter processes (which never execute frontend/obs-main.cpp)
    // against process termination on broken sockets/pipes.
    signal(SIGPIPE, SIG_IGN);
    return JNI_VERSION_1_6;
}

extern "C" JNIEXPORT jint JNICALL
Java_org_obsandroid_port_NativeBridge_targetVideoFps(JNIEnv *, jclass)
{
    AndroidCallbackScope callback;
    if (!callback) return 0;
    obs_video_info ovi{};
    if (obs_initialized() && obs_get_video_info(&ovi) && ovi.fps_num > 0 && ovi.fps_den > 0) {
        int fps = int(ovi.fps_num / ovi.fps_den);
        if (fps >= 15 && fps <= 120) return fps;
    }
    return 30;
}

extern "C" JNIEXPORT jlong JNICALL
Java_org_obsandroid_port_NativeBridge_targetVideoIntervalNs(JNIEnv *, jclass)
{
    AndroidCallbackScope callback;
    if (!callback || !obs_initialized()) return 0;
    return static_cast<jlong>(obs_get_frame_interval_ns());
}

extern "C" JNIEXPORT void JNICALL
Java_org_obsandroid_port_NativeBridge_routeAvailable(JNIEnv*, jclass) {
    MobileReconnect::routeAvailable();
}
