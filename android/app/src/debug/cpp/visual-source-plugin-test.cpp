// SPDX-License-Identifier: GPL-2.0-or-later
#include <jni.h>
#include "android-rgba-frame.h"
#include <android/bitmap.h>
#include <cstring>
#include "../../main/cpp/android-multistream.h"
#include <obs.h>
#include <obs.hpp>
#include <util/platform-android.h>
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

// Exercise the same AUX_VIEW -> MAIN_VIEW lifecycle as the Flutter 9:16 editor.
// Only generated color charts are used. The host verifies the four corners.
extern "C" JNIEXPORT jstring JNICALL
Java_org_obsandroid_port_MediaPreviewReceiver_runMediaProbe(JNIEnv *env, jclass, jstring files)
{
    const auto dir = text(env, files);
    json report = json::object();
    auto sample = [](obs_source_t *src, uint32_t w, uint32_t h) {
        json points = json::array();
        const auto image = pixels(src, w, h);
        for (auto y : {h / 4, 3 * h / 4}) for (auto x : {w / 4, 3 * w / 4}) {
            auto i = (y * w + x) * 4;
            points.push_back({image[i], image[i+1], image[i+2], image[i+3]});
        }
        return points;
    };
    for (std::string name : {"r0", "r90", "r180", "r270", "async90", "restart90", "cached90", "alpha", "rtmp", "rtsp"}) {
        const bool network = name == "rtmp" || name == "rtsp", stinger = name == "alpha";
        const bool cached = name == "cached90";
        const bool localPreview = !network && !stinger && !cached;
        OBSDataAutoRelease cfg = obs_data_create();
        obs_data_set_bool(cfg, "is_local_file", !network);
        obs_data_set_bool(cfg, "close_when_inactive", localPreview && name != "restart90");
        obs_data_set_bool(cfg, "restart_on_activate", true);
        obs_data_set_bool(cfg, "looping", !network);
        obs_data_set_bool(cfg, "is_stinger", stinger);
        obs_data_set_bool(cfg, "full_decode", cached);
        obs_data_set_bool(cfg, "linear_alpha", name == "async90");
        if (network) {
            if (!std::ifstream(dir + "/" + name + ".enabled")) continue;
            if (name == "rtsp") {
                obs_data_set_string(cfg, "input", "rtsp://127.0.0.1:19864/chart");
                obs_data_set_string(cfg, "ffmpeg_options", "rtsp_transport=tcp");
            } else {
                obs_data_set_string(cfg, "input", "rtmp://127.0.0.1:19863/live/chart");
            }
        } else {
            auto path = dir + "/" + (name == "async90" || name == "restart90" || cached ? "r90" : name)
                        + (stinger ? ".webm" : ".mp4");
            obs_data_set_string(cfg, "local_file", path.c_str());
        }
        OBSSourceAutoRelease src = obs_source_create("ffmpeg_source", name.c_str(), cfg, nullptr);
        if (!src) { report[name]["error"] = "missing media source"; continue; }
        OBSSceneAutoRelease owner = obs_scene_create_private("9:16 media test");
        auto *scene = obs_scene_get_source(owner);
        OBSDataAutoRelease dims = obs_source_get_settings(scene);
        obs_data_set_bool(dims, "custom_size", true);
        obs_data_set_int(dims, "cx", 180);
        obs_data_set_int(dims, "cy", 320);
        obs_source_load2(scene);
        obs_scene_add(owner, src);
        auto &result = report[name];
        if (name == "restart90") os_sleep_ms(250); // preload before opening the editor
        if (localPreview) obs_source_inc_showing(scene);
        else obs_source_inc_active(scene);
        for (int i = 0; i < (network ? 210 : 60) && !obs_source_get_width(src); ++i) os_sleep_ms(50);
        os_sleep_ms(130);
        auto w = obs_source_get_width(src), h = obs_source_get_height(src);
        result["size"] = {w, h};
        result["active"] = obs_source_active(src);
        result["showing"] = obs_source_showing(src);
        if (w && h && w <= 640 && h <= 640) result["frame"] = sample(src, w, h);
        if (w == 180 && h == 320 && obs_source_get_width(scene) == w && obs_source_get_height(scene) == h)
            result["portrait_scene"] = sample(scene, w, h);
        if (localPreview) {
            obs_source_inc_active(scene);
            os_sleep_ms(370);
            result["playing"] = obs_source_media_get_state(src) == OBS_MEDIA_STATE_PLAYING;
            if (w && h && w <= 640 && h <= 640) result["live"] = sample(src, w, h);
        }
        if (name == "r0" && w == 320 && h == 180) {
            for (auto id : {"color_filter_v2", "chroma_key_filter_v2", "crop_filter"}) {
                OBSDataAutoRelease settings = obs_data_create();
                obs_data_set_double(settings, "saturation", -1.0);
                obs_data_set_int(settings, "left", 32);
                OBSSourceAutoRelease filter = obs_source_create_private(id, id, settings);
                if (!filter) continue;
                obs_source_filter_add(src, filter);
                os_sleep_ms(130);
                auto fw = obs_source_get_width(src);
                result[id]["width"] = fw;
                if (fw && fw <= w) result[id]["frame"] = sample(src, fw, h);
                obs_source_filter_remove(src, filter);
                os_sleep_ms(65);
            }
            obs_source_media_play_pause(src, true);
            os_sleep_ms(130);
            obs_source_media_set_time(src, 3000);
            os_sleep_ms(520);
            result["paused_seek"] = sample(src, w, h);
            obs_source_media_play_pause(src, false);
            os_sleep_ms(220);
            result["resumed"] = sample(src, w, h);
        }
        obs_source_dec_active(scene);
        if (localPreview) {
            os_sleep_ms(380);
            if (w && h && w <= 640 && h <= 640) result["after_stop"] = sample(src, w, h);
            obs_source_dec_showing(scene);
            os_sleep_ms(220);
            result["hidden"] = !obs_source_showing(src) && !obs_source_active(src);
            result["hidden_width"] = obs_source_get_width(src);
        }
        if (name == "restart90") {
            // Change the file during idle playback, then verify a different orientation on resume.
            obs_source_inc_active(scene);
            os_sleep_ms(280);
            obs_android_set_app_foreground(false);
            os_sleep_ms(180);
            OBSDataAutoRelease replacement = obs_data_create();
            obs_data_set_string(replacement, "local_file", (dir + "/r180.mp4").c_str());
            obs_source_update(src, replacement);
            os_sleep_ms(480);
            obs_android_set_app_foreground(true);
            os_sleep_ms(400);
            if (obs_source_get_width(src) == 320 && obs_source_get_height(src) == 180)
                result["background_replace"] = sample(src, 320, 180);
            obs_source_dec_active(scene);
        }
    }
    return env->NewStringUTF(report.dump().c_str());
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
    const std::string folder = text(env, jfiles) + "/..";
    if (std::ifstream(folder + "/portrait.list")) {
        std::ifstream input(folder + "/portrait.list");
        std::ofstream trace(folder + "/portrait-results.ndjson");
        const char *id = nullptr, *base = nullptr;
        for (size_t i=0; obs_enum_input_types2(i, &id, &base); ++i) {
            const auto flags = obs_get_source_output_flags(id);
            if (obs_get_latest_input_type_id(base) != std::string(id) ||
                (flags & (OBS_SOURCE_CAP_DISABLED | OBS_SOURCE_DEPRECATED)) ||
                !(flags & (OBS_SOURCE_VIDEO | OBS_SOURCE_AUDIO))) continue;
            trace << json{{"available",id},{"visual",!!(flags & OBS_SOURCE_VIDEO)},{"audio",!!(flags & OBS_SOURCE_AUDIO)}}.dump() << std::endl;
        }
        auto *root = obs_scene_create("[V] 9x16 Probe");
        auto *scene = obs_scene_get_source(root);
        auto *dims = obs_source_get_settings(scene);
        obs_data_set_bool(dims, "custom_size",true);
        obs_data_set_int(dims,"cx",720); obs_data_set_int(dims,"cy",1280);
        obs_source_load2(scene);
        obs_data_release(dims);
        auto *seed = obs_data_create();
        obs_data_set_int(seed,"color",0xff00ff00);
        auto *green = obs_source_create("color_source_v3","Probe Green",seed,nullptr);
        obs_data_release(seed);
        obs_source_info au{};
        au.id="portrait_probe_tone"; au.type=OBS_SOURCE_TYPE_INPUT; au.output_flags=OBS_SOURCE_AUDIO;
        au.get_name=[](void *){return "Probe Tone";};
        au.create=[](obs_data_t *,obs_source_t *)->void*{return new int(0);};
        au.destroy=[](void *x){delete static_cast<int*>(x);};
        obs_register_source(&au);
        auto *sine = obs_source_create(au.id,"Portrait tone",nullptr,nullptr);
        unsigned sample=0;
        auto t0=os_gettime_ns();
        bool rec=obs_android_vertical_start_record((folder+"/portrait.mp4").c_str(),720,1280,3000,"[V] 9x16 Probe",4);
        auto now=[&](){return (os_gettime_ns()-t0)/1000000ULL;};
        trace << json{{"recording",rec},{"width",obs_source_get_width(scene)},{"height",obs_source_get_height(scene)}}.dump()<<std::endl;
        if(!rec) obs_source_inc_active(scene);
        std::string line;
        while(std::getline(input,line)) {
            if(line.empty()) continue;
            auto spec=json::parse(line);
            std::string type=spec.at("type");
            trace << json{{"starting",type},{"ms",now()}}.dump()<<std::endl;
            auto *cfg=obs_data_create_from_json(spec.at("cfg").dump().c_str());
            if(type=="browser_source" || type=="android_chat_source") obs_data_set_string(cfg,"url",text(env,jurl).c_str());
            auto *src=obs_source_create(type.c_str(),("Probe "+type).c_str(),cfg,nullptr);
            obs_data_release(cfg);
            auto *item=src ? obs_scene_add(root,src):nullptr;
            if(item) {
                obs_transform_info info{};
                vec2_set(&info.pos,360,640); vec2_set(&info.bounds,720,1280); vec2_set(&info.scale,1,1);
                info.alignment=OBS_ALIGN_CENTER;info.bounds_alignment=OBS_ALIGN_CENTER;info.bounds_type=OBS_BOUNDS_SCALE_INNER;
                obs_sceneitem_set_info2(item,&info);

                for(int count=0;count<3;++count) {
                    if(type=="phandasm_waveform_source") {
                        for(int t=0;t<55;t++) feed_tone(sine,sample,true);
                    } else os_sleep_ms(600);
                    auto pix=pixels(scene,720,1280);
                    int nz=0,alpha=0;
                    for(size_t k=0;k<pix.size();k+=4) {
                        if(pix[k+3]>10) ++alpha;
                        if(pix[k]>25||pix[k+1]>25||pix[k+2]>25) ++nz;
                    }
                    trace << json{{"type",type},{"ms",now()},{"w",obs_source_get_width(src)},{"h",obs_source_get_height(src)},{"active",obs_source_active(src)},{"rgb",nz},{"alpha",alpha}}.dump()<<std::endl;
                    if(count && nz>30) break;
                }
                obs_sceneitem_remove(item);
            }
            if(src) {obs_source_remove(src); obs_source_release(src);}
            trace << json{{"finished",type},{"ms",now()}}.dump()<<std::endl;
        }
        if(rec) obs_android_vertical_stop_record(); else obs_source_dec_active(scene);
        obs_source_release(sine);obs_source_release(green);
        obs_scene_release(root);
        trace << "{\"done\":true}" << std::endl;
        return env->NewStringUTF("{\"finished\":true}");
    }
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
