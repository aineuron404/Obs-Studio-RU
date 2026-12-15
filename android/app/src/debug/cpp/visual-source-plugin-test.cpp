// SPDX-License-Identifier: GPL-2.0-or-later
#include <jni.h>
#include "android-rgba-frame.h"
#include <android/bitmap.h>
#include <cstring>
#include "../../main/cpp/android-multistream.h"
#include <obs.h>
#include <util/platform.h>
#include <nlohmann/json.hpp>
#include <algorithm>
#include <array>
#include <cmath>
#include <fstream>
#include <stdexcept>
#include <vector>

extern "C" JNIEXPORT jboolean JNICALL
Java_org_obsandroid_port_MultichatRegressionActivity_verticalRecording(JNIEnv *env, jclass, jstring path, jint width)
{
    if (!path) return obs_android_vertical_stop_record();
    const char *file = env->GetStringUTFChars(path, nullptr);
    if (!file) return false;
    bool started = obs_android_vertical_start_record(file, width, width * 16 / 9, 3500, "", 0);
    env->ReleaseStringUTFChars(path, file);
    return started;
}

namespace {
using json = nlohmann::json;
void require(bool ok, const char *message) { if (!ok) throw std::runtime_error(message); }
std::string text(JNIEnv *env, jstring value) {
    const char *raw = env->GetStringUTFChars(value, nullptr);
    std::string result(raw ? raw : "");
    if (raw) env->ReleaseStringUTFChars(value, raw);
    return result;
}
std::vector<uint8_t> pixels(obs_source_t *source, uint32_t w, uint32_t h) {
    std::vector<uint8_t> result(w * h * 4);
    obs_enter_graphics();
    auto *render = gs_texrender_create(GS_RGBA, GS_ZS_NONE);
    auto *stage = gs_stagesurface_create(w, h, GS_RGBA);
    if (gs_texrender_begin(render, w, h)) {
        vec4 zero{};
        gs_clear(GS_CLEAR_COLOR, &zero, 0, 0);
        gs_ortho(0, float(w), 0, float(h), -1, 1);
        obs_source_video_render(source);
        gs_texrender_end(render);
        gs_stage_texture(stage, gs_texrender_get_texture(render));
        uint8_t *data = nullptr; uint32_t stride = 0;
        if (gs_stagesurface_map(stage, &data, &stride)) {
            for (uint32_t y = 0; y < h; ++y) std::copy_n(data + stride * y, w * 4, result.data() + w * 4 * y);
            gs_stagesurface_unmap(stage);
        }
    }
    gs_stagesurface_destroy(stage); gs_texrender_destroy(render);
    obs_leave_graphics();
    return result;
}
bool await_color(obs_source_t *source, bool magenta, bool transparent = false) {
    for (int attempt = 0; attempt < 120; ++attempt) {
        auto image = pixels(source, 256, 128);
        auto *center = image.data() + (50 * 256 + 50) * 4;
        bool correct = magenta ? center[0] > 180 && center[1] < 70 && center[2] > 180
                               : center[0] < 70 && center[1] > 180 && center[2] < 70;
        if (correct && (!transparent || image[(110 * 256 + 230) * 4 + 3] < 20)) return true;
        os_sleep_ms(50);
    }
    return false;
}
std::string document(bool magenta) {
    return "<div style='width:200px;height:100px;background:" + std::string(magenta ? "#ff00ff" : "#00ff00") + "'></div>";
}
void write(const std::string &path, bool magenta) { std::ofstream out(path); out << document(magenta); require(out.good(), "Cannot write HTML fixture"); }

void feed_tone(obs_source_t *source, unsigned &sample, bool audible) {
    std::array<float, 480> samples{};
    for (auto &value : samples) value = audible ? 0.8f * std::sin(float(sample++) * 6.2831853f * 1000.0f / 48000.0f) : 0;
    obs_source_audio audio{};
    audio.data[0] = audio.data[1] = reinterpret_cast<uint8_t *>(samples.data());
    audio.frames = samples.size(); audio.speakers = SPEAKERS_STEREO;
    audio.format = AUDIO_FORMAT_FLOAT_PLANAR; audio.samples_per_sec = 48000;
    audio.timestamp = os_gettime_ns();
    obs_source_output_audio(source, &audio);
    os_sleep_ms(10);
}
unsigned upper_pixels(obs_source_t *wave) {
    auto image = pixels(wave, 320, 160);
    unsigned lit = 0;
    for (unsigned y = 0; y < 110; ++y) for (unsigned x = 0; x < 320; ++x)
        if (image[(y * 320 + x) * 4 + 3] > 100) ++lit;
    return lit;
}
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_obsandroid_port_VisualSourcePluginTestActivity_measureAlpha(JNIEnv *env, jclass, jobject bitmap, jboolean paired)
{
    AndroidBitmapInfo info{};
    if (AndroidBitmap_getInfo(env, bitmap, &info) != 0) return nullptr;
    AndroidRgbaFrame frame;
    std::vector<uint32_t> seed(info.stride / 4 * info.height);
    uint32_t rng = 97;
    for (auto &pixel : seed) {
        rng = 1664525u * rng + 1013904223u;
        pixel = !paired && (rng >> 24) < 180 ? 0xfffd0201u : rng;
    }
    std::vector<double> samples;
    for (int i = -8; i < 48; ++i) {
        void *dst = nullptr;
        if (AndroidBitmap_lockPixels(env, bitmap, &dst) != 0) return nullptr;
        std::memcpy(dst, seed.data(), seed.size() * 4);
        AndroidBitmap_unlockPixels(env, bitmap);
        auto start = os_gettime_ns();
        if (!frame.submitBitmap(env, bitmap, paired, true)) return nullptr;
        auto elapsed = os_gettime_ns() - start;
        if (i >= 0) samples.push_back(elapsed / 1000.0);
    }
    std::sort(samples.begin(), samples.end());
    json stats{{"median", (samples[23]+samples[24])/2}, {"p95", samples[45]}, {"n", samples.size()}};
    return env->NewStringUTF(stats.dump().c_str());
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_obsandroid_port_VisualSourcePluginTestActivity_runProbe(JNIEnv *env, jclass cls, jstring jfiles, jstring jurl)
{
    json report;
    obs_source_t *html = nullptr, *wave = nullptr, *tone = nullptr;
    obs_data_t *settings = obs_data_create();
    try {
        obs_data_set_bool(settings, "fixed_size", true);
        obs_data_set_int(settings, "width", 256); obs_data_set_int(settings, "height", 128);
        obs_data_set_string(settings, "text", document(false).c_str());
        html = obs_source_create("html_source", "HTML plugin fixture", settings, nullptr);
        require(html, "HTML Source not registered");
        obs_source_inc_showing(html);
        require(await_color(html, false, true), "Inline HTML/alpha pixels missing");
        report["html_inline_alpha"] = true;
        obs_data_set_bool(settings, "fixed_size", false);
        obs_source_update(html, settings);
        for (int i = 0; i < 100 && (obs_source_get_width(html) != 200 || obs_source_get_height(html) != 100); ++i) os_sleep_ms(50);
        require(obs_source_get_width(html) == 200 && obs_source_get_height(html) == 100, "HTML automatic dimensions incorrect");
        report["html_auto_size"] = true;
        obs_data_set_bool(settings, "fixed_size", true);
        obs_data_set_int(settings, "html_source", 1);
        const auto file = text(env, jfiles) + "/fixture.html";
        write(file, false);
        obs_data_set_string(settings, "html_path", file.c_str());
        obs_data_set_bool(settings, "refresh", true); obs_data_set_int(settings, "sleep", 100);
        obs_source_update(html, settings);
        require(await_color(html, false), "Local HTML file pixels missing");
        os_sleep_ms(1200); write(file, true);
        require(await_color(html, true), "Local HTML automatic refresh failed");
        report["html_file_refresh"] = true;
        obs_data_set_int(settings, "html_source", 2);
        obs_data_set_string(settings, "html_url", text(env, jurl).c_str());
        obs_source_update(html, settings);
        require(await_color(html, false), "HTML URL pixels missing");
        auto set_color = env->GetStaticMethodID(cls, "setWebFixtureColor", "(Z)V");
        env->CallStaticVoidMethod(cls, set_color, JNI_TRUE);
        require(await_color(html, true), "HTML URL automatic refresh failed");
        report["html_url_refresh"] = true;
        obs_data_set_int(settings, "html_source", 0);
        obs_data_set_bool(settings, "fixed_size", false);
        obs_data_set_string(settings, "text", "<span style='color:#00ff00'>MMMM</span>");
        obs_data_set_int(settings, "font_size", 12);
        obs_source_update(html, settings);
        for (int i = 0; i < 100 && obs_source_get_width(html) != 64; ++i) os_sleep_ms(50);
        require(obs_source_get_width(html) == 64, "Small font size was not applied");
        obs_data_set_int(settings, "font_size", 48);
        obs_source_update(html, settings);
        for (int i = 0; i < 100 && obs_source_get_width(html) < 128; ++i) os_sleep_ms(50);
        require(obs_source_get_width(html) >= 128, "Large font size was not applied");
        auto *properties = obs_source_properties(html);
        require(obs_properties_get(properties, "font_size") != nullptr, "Mobile font controls missing");
        obs_properties_destroy(properties);
        report["html_mobile_font_controls"] = true;

        obs_source_info input{};
        input.id = "visual_plugin_test_audio"; input.type = OBS_SOURCE_TYPE_INPUT;
        input.output_flags = OBS_SOURCE_AUDIO;
        input.get_name = [](void *) { return "Plugin test audio"; };
        input.create = [](obs_data_t *, obs_source_t *) -> void * { return new int(0); };
        input.destroy = [](void *data) { delete static_cast<int *>(data); };
        obs_register_source(&input);
        tone = obs_source_create("visual_plugin_test_audio", "Plugin test tone", nullptr, nullptr);
        require(tone, "Audio fixture missing");
        obs_data_release(settings); settings = obs_data_create();
        obs_data_set_string(settings, "audio_source", "Plugin test tone");
        obs_data_set_string(settings, "display_mode", "bar");
        obs_data_set_int(settings, "width", 320); obs_data_set_int(settings, "height", 160);
        obs_data_set_int(settings, "bar_width", 8); obs_data_set_int(settings, "bar_gap", 2);
        wave = obs_source_create("phandasm_waveform_source", "Waveform plugin fixture", settings, nullptr);
        require(wave, "Waveform not registered");
        obs_source_inc_showing(wave);
        unsigned sample = 0;
        for (int i = 0; i < 100; ++i) feed_tone(tone, sample, false);
        auto silent = upper_pixels(wave);
        for (int i = 0; i < 150; ++i) feed_tone(tone, sample, true);
        auto audible = upper_pixels(wave);
        report["waveform_silent_pixels"] = silent; report["waveform_audio_pixels"] = audible;
        require(audible > silent + 20, "Waveform did not react to real PCM audio");
        report["waveform_audio_reactive"] = true;
        report["pass"] = true;
    } catch (const std::exception &error) { report["pass"] = false; report["error"] = error.what(); }
    if (wave) { obs_source_dec_showing(wave); obs_source_remove(wave); obs_source_release(wave); }
    if (html) { obs_source_dec_showing(html); obs_source_remove(html); obs_source_release(html); }
    if (tone) { obs_source_remove(tone); obs_source_release(tone); }
    obs_data_release(settings);
    return env->NewStringUTF(report.dump().c_str());
}
