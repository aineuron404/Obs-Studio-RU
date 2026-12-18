#include "android-session-gate.h"
#include "mobile-reconnect.h"
#ifdef OBS_RUST_CORE
#include "android-rust-core.h"
#endif
// SPDX-License-Identifier: GPL-2.0-or-later
#include <jni.h>
#include <obs.h>
#include <util/platform-android.h>
#include <android/log.h>
#include <signal.h>
#include <mutex>
#include <string>
#include <vector>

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

// ---------------------------------------------------------------------------
// Native Rust Core Bridges: SRTLA v2 Bonding, NEON WS Masking, Streaming B64
// ---------------------------------------------------------------------------

extern "C" JNIEXPORT jlong JNICALL
Java_org_obsandroid_port_NativeBridge_rustSrtlaCreate(JNIEnv *, jclass)
{
#ifdef OBS_RUST_CORE
    return reinterpret_cast<jlong>(obs_rust_srtla_create());
#else
    return 0;
#endif
}

extern "C" JNIEXPORT jint JNICALL
Java_org_obsandroid_port_NativeBridge_rustSrtlaPort(JNIEnv *, jclass, jlong handle)
{
#ifdef OBS_RUST_CORE
    return handle ? obs_rust_srtla_port(reinterpret_cast<const ObsRustSrtla *>(handle)) : 0;
#else
    (void)handle;
    return 0;
#endif
}

extern "C" JNIEXPORT jint JNICALL
Java_org_obsandroid_port_NativeBridge_rustSrtlaActivePaths(JNIEnv *, jclass, jlong handle)
{
#ifdef OBS_RUST_CORE
    return handle ? obs_rust_srtla_active_paths(reinterpret_cast<const ObsRustSrtla *>(handle)) : 0;
#else
    (void)handle;
    return 0;
#endif
}

extern "C" JNIEXPORT jboolean JNICALL
Java_org_obsandroid_port_NativeBridge_rustSrtlaSetRoute(
    JNIEnv *env, jclass, jlong handle, jint index, jlong netHandle, jbyteArray ipBytes, jint port)
{
#ifdef OBS_RUST_CORE
    if (!handle) return JNI_FALSE;
    auto *s = reinterpret_cast<ObsRustSrtla *>(handle);
    if (!ipBytes) {
        return obs_rust_srtla_set_route(s, index, 0, nullptr, 0, 0) ? JNI_TRUE : JNI_FALSE;
    }
    const jsize len = env->GetArrayLength(ipBytes);
    if (len != 4 && len != 16) return JNI_FALSE;
    uint8_t ip[16]{};
    env->GetByteArrayRegion(ipBytes, 0, len, reinterpret_cast<jbyte *>(ip));
    if (port < 0 || port > 65535) return JNI_FALSE;
    return obs_rust_srtla_set_route(s, index, static_cast<int64_t>(netHandle), ip, size_t(len), uint16_t(port))
               ? JNI_TRUE
               : JNI_FALSE;
#else
    (void)env; (void)handle; (void)index; (void)netHandle; (void)ipBytes; (void)port;
    return JNI_FALSE;
#endif
}

extern "C" JNIEXPORT void JNICALL
Java_org_obsandroid_port_NativeBridge_rustSrtlaDestroy(JNIEnv *, jclass, jlong handle)
{
#ifdef OBS_RUST_CORE
    if (handle) obs_rust_srtla_destroy(reinterpret_cast<ObsRustSrtla *>(handle));
#else
    (void)handle;
#endif
}

extern "C" JNIEXPORT jboolean JNICALL
Java_org_obsandroid_port_NativeBridge_rustWsMaskInplace(
    JNIEnv *env, jclass, jbyteArray payload, jint len, jint maskLe)
{
#ifdef OBS_RUST_CORE
    if (!payload || len <= 0) return JNI_TRUE;
    const jsize cap = env->GetArrayLength(payload);
    const size_t n = size_t(len < cap ? len : cap);
    jbyte *ptr = env->GetByteArrayElements(payload, nullptr);
    if (!ptr) return JNI_FALSE;
    obs_rust_ws_mask_inplace(reinterpret_cast<uint8_t *>(ptr), n, static_cast<uint32_t>(maskLe));
    env->ReleaseByteArrayElements(payload, ptr, 0);
    return JNI_TRUE;
#else
    (void)env; (void)payload; (void)len; (void)maskLe;
    return JNI_FALSE;
#endif
}

extern "C" JNIEXPORT jbyteArray JNICALL
Java_org_obsandroid_port_NativeBridge_rustExtractJsonImageB64(JNIEnv *env, jclass, jbyteArray jsonBytes)
{
#ifdef OBS_RUST_CORE
    if (!jsonBytes) return nullptr;
    const jsize len = env->GetArrayLength(jsonBytes);
    if (len < 16 || len > 16 * 1024 * 1024) return nullptr;
    jbyte *src = env->GetByteArrayElements(jsonBytes, nullptr);
    if (!src) return nullptr;
    // Decoded binary is always <= (len * 3) / 4 + 4
    const size_t maxOut = (size_t(len) * 3u) / 4u + 16u;
    std::vector<uint8_t> decoded(maxOut);
    const intptr_t outLen = obs_rust_extract_json_image_b64(
        reinterpret_cast<const uint8_t *>(src), size_t(len), decoded.data(), decoded.size());
    env->ReleaseByteArrayElements(jsonBytes, src, JNI_ABORT);
    if (outLen <= 0) return nullptr;
    jbyteArray out = env->NewByteArray(jsize(outLen));
    if (out) {
        env->SetByteArrayRegion(out, 0, jsize(outLen), reinterpret_cast<const jbyte *>(decoded.data()));
    }
    return out;
#else
    (void)env; (void)jsonBytes;
    return nullptr;
#endif
}
