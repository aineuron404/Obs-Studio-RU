// SPDX-License-Identifier: GPL-2.0-or-later
// Render the production filter on Android GLES and inspect actual output pixels.
#include <obs.h>
#include <util/platform-android.h>
#include <util/platform.h>
#include <atomic>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <mutex>
#include <vector>
#include "../app/src/main/cpp/android-frame-style-filter.h"

namespace {
constexpr uint32_t width = 640, height = 360;
std::mutex pixel_mutex;
std::vector<uint8_t> pixels(width * height * 4);
std::atomic<unsigned> frames{0};
#define REQUIRE(condition) do { if (!(condition)) { std::fprintf(stderr, "FRAME_STYLE_FAIL line=%d: %s\n", __LINE__, #condition); std::exit(1); } } while (0)

void on_frame(void *, video_data *frame)
{
    std::lock_guard<std::mutex> lock(pixel_mutex);
    for (uint32_t y = 0; y < height; ++y)
        std::memcpy(pixels.data() + y * width * 4, frame->data[0] + y * frame->linesize[0], width * 4);
    frames.fetch_add(1);
}

bool green(int x, int y)
{
    const auto *p = pixels.data() + (y * width + x) * 4;
    return p[0] < 60 && p[1] > 190 && p[2] < 60;
}
bool red(int x, int y)
{
    const auto *p = pixels.data() + (y * width + x) * 4;
    return p[0] > 190 && p[1] < 60 && p[2] < 60;
}
bool white(int x, int y)
{
    const auto *p = pixels.data() + (y * width + x) * 4;
    return p[0] > 230 && p[1] > 230 && p[2] > 230;
}

obs_source_t *color(const char *name, uint32_t rgba, int w, int h)
{
    obs_data_t *s = obs_data_create();
    obs_data_set_int(s, "color", rgba);
    obs_data_set_int(s, "width", w);
    obs_data_set_int(s, "height", h);
    obs_source_t *source = obs_source_create("color_source_v3", name, s, nullptr);
    obs_data_release(s);
    REQUIRE(source);
    return source;
}

void settle()
{
    const auto start = frames.load();
    for (int i = 0; i < 100 && frames.load() < start + 6; ++i) os_sleep_ms(25);
    REQUIRE(frames.load() >= start + 6);
}

void check_rect(const char *label, int x, int y, int w, int h, int pad, bool corners)
{
    settle();
    std::lock_guard<std::mutex> lock(pixel_mutex);
    const int l = x + pad, r = x + w - pad, t = y + pad, b = y + h - pad;
    const int cx = (l + r) / 2, cy = (t + b) / 2;
    const bool left = green(l + 3, cy), right = green(r - 3, cy);
    const bool top = green(cx, t + 3), bottom = green(cx, b - 3);
    std::printf("%s edges=%d,%d,%d,%d center=%d corner=%d\n", label,
        left, right, top, bottom, red(cx, cy), white(l + 1, t + 1));
    const auto *center = pixels.data() + (cy * width + cx) * 4;
    std::printf("CENTER rgb=%u,%u,%u alpha=%u\n", center[0], center[1], center[2], center[3]);
    REQUIRE(left && right && top && bottom && red(cx, cy));
    if (corners) REQUIRE(white(l + 1, t + 1));
}
}

int main(int argc, char **argv)
{
    REQUIRE(argc == 4);
    REQUIRE(obs_android_set_paths(argv[1], argv[2], argv[3]));
    REQUIRE(obs_startup("en-US", argv[1], nullptr));
    obs_audio_info audio{};
    audio.samples_per_sec = 48000; audio.speakers = SPEAKERS_STEREO;
    REQUIRE(obs_reset_audio(&audio));
    char graphics[1024];
    std::snprintf(graphics, sizeof(graphics), "%s/libobs-opengl.so", argv[3]);
    obs_video_info info{};
    info.graphics_module = graphics; info.fps_num = 30; info.fps_den = 1;
    info.base_width = info.output_width = width; info.base_height = info.output_height = height;
    // Match the established Android graphics probe: BGRA output with an
    // explicit conversion to RGBA for channel-stable CPU pixel inspection.
    info.output_format = VIDEO_FORMAT_BGRA; info.colorspace = VIDEO_CS_709;
    info.range = VIDEO_RANGE_FULL; info.scale_type = OBS_SCALE_BILINEAR;
    REQUIRE(obs_reset_video(&info) == OBS_VIDEO_SUCCESS);
    char module_path[1024], module_data[1024];
    std::snprintf(module_path, sizeof(module_path), "%s/libimage-source.so", argv[3]);
    std::snprintf(module_data, sizeof(module_data), "%s/obs-modules/core/image-source", argv[1]);
    obs_module_t *module = nullptr;
    REQUIRE(obs_open_module(&module, module_path, module_data) == MODULE_SUCCESS && obs_init_module(module));
    android_frame_style_filter_register();
    obs_post_load_modules();
    obs_data_t *private_data = obs_get_private_data();
    obs_data_set_bool(private_data, "AbsoluteCoordinates", true);
    obs_data_release(private_data);

    obs_scene_t *scene = obs_scene_create("Frame style pixel validation");
    obs_source_t *background = color("White background", 0xffffffff, width, height);
    REQUIRE(obs_scene_add(scene, background));
    obs_source_t *source = color("Wide red source", 0xff0000ff, 320, 180);
    obs_data_t *settings = obs_data_create();
    obs_data_set_int(settings, "border_color", 0xff00ff00);
    obs_data_set_int(settings, "border_width", 10);
    obs_data_set_int(settings, "corner_radius", 20);
    obs_data_set_int(settings, "shadow_blur", 12);
    obs_source_t *filter = obs_source_create("android_frame_style_filter", "Frame", settings, nullptr);
    REQUIRE(filter);
    obs_source_filter_add(source, filter);
    obs_sceneitem_t *item = obs_scene_add(scene, source);
    REQUIRE(item);
    vec2 position;
    vec2_set(&position, 20.0f, 20.0f);
    obs_sceneitem_set_pos(item, &position);
    obs_set_output_source(0, obs_scene_get_source(scene));
    video_scale_info conversion{};
    conversion.format = VIDEO_FORMAT_RGBA; conversion.width = width; conversion.height = height;
    conversion.range = VIDEO_RANGE_FULL; conversion.colorspace = VIDEO_CS_709;
    obs_add_raw_video_callback(&conversion, on_frame, nullptr);

    check_rect("UNCROPPED", 20, 20, 368, 228, 24, true);
    obs_sceneitem_crop crop{};
    crop.left = 120; crop.right = 20;
    obs_sceneitem_set_crop(item, &crop);
    check_rect("ASYMMETRIC_SQUARE", 20, 20, 228, 228, 24, true);
    {
        std::lock_guard<std::mutex> lock(pixel_mutex);
        const auto *shadow = pixels.data() + (231 * width + 134) * 4;
        std::printf("SHADOW rgb=%u,%u,%u\n", shadow[0], shadow[1], shadow[2]);
        REQUIRE(shadow[0] < 245 && shadow[1] < 245 && shadow[2] < 245);
    }
    obs_data_set_int(settings, "source_blur", 35);
    obs_source_update(filter, settings);
    check_rect("BLURRED_SQUARE", 20, 20, 228, 228, 24, true);
    obs_data_set_int(settings, "source_blur", 0);
    obs_source_update(filter, settings);

    obs_sceneitem_t *second = obs_scene_add(scene, source);
    vec2_set(&position, 300.0f, 20.0f);
    obs_sceneitem_set_pos(second, &position);
    obs_sceneitem_crop second_crop{}; second_crop.left = 50;
    obs_sceneitem_set_crop(second, &second_crop);
    check_rect("SHARED_SOURCE_SQUARE", 20, 20, 228, 228, 24, true);
    check_rect("SHARED_SOURCE_RECTANGLE", 300, 20, 318, 228, 24, true);
    obs_sceneitem_remove(second);

    crop = {};
    obs_sceneitem_set_crop(item, &crop);
    obs_transform_info transform{};
    obs_sceneitem_get_info2(item, &transform);
    transform.bounds_type = OBS_BOUNDS_SCALE_OUTER;
    vec2_set(&transform.bounds, 228.0f, 228.0f);
    transform.bounds_alignment = OBS_ALIGN_CENTER;
    transform.crop_to_bounds = true;
    obs_sceneitem_set_info2(item, &transform);
    check_rect("BOUNDS_SQUARE", 20, 20, 228, 228, 24, true);

    transform.bounds_type = OBS_BOUNDS_NONE;
    transform.crop_to_bounds = false;
    obs_sceneitem_set_info2(item, &transform);
    obs_data_set_bool(settings, "shadow_enabled", false);
    obs_data_set_int(settings, "padding", 0);
    obs_source_update(filter, settings);
    crop.left = 140;
    obs_sceneitem_set_crop(item, &crop);
    check_rect("NO_PADDING_SQUARE", 20, 20, 180, 180, 0, true);
    crop.left = 0;
    obs_sceneitem_set_crop(item, &crop);
    check_rect("CROP_REMOVED", 20, 20, 320, 180, 0, true);
    crop.left = 319; crop.bottom = 179;
    obs_sceneitem_set_crop(item, &crop);
    settle();
    std::puts("ONE_PIXEL_CROP_PASS");

    obs_remove_raw_video_callback(on_frame, nullptr);
    obs_set_output_source(0, nullptr);
    obs_source_remove(obs_scene_get_source(scene));
    obs_source_remove(source); obs_source_remove(background);
    obs_source_release(filter); obs_source_release(source); obs_source_release(background);
    obs_scene_release(scene); obs_data_release(settings);
    while (obs_wait_for_destroy_queue()) {}
    obs_shutdown();
    std::puts("FRAME_STYLE_PASS manual_crop=bounds_crop=border=corners=shadow=blur=shared_source=pixels_verified");
    return 0;
}
