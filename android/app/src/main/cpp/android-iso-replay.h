// SPDX-License-Identifier: GPL-2.0-or-later
#pragma once

#include <cstddef>

void android_iso_replay_register();
void android_iso_replay_shutdown();
bool android_iso_replay_busy();
bool android_iso_replay_quiesce();
void android_iso_replay_resume();
extern "C" {
void obs_android_replay_set_budget_mb(int mb);
bool obs_android_iso_start(const char *config_json);
void obs_android_iso_stop();
bool obs_android_iso_get_stats(char *out_buf, size_t out_cap);
bool obs_android_replay_start(const char *source_name, int max_seconds, int width, int height, int bitrate_kbps);
void obs_android_replay_stop();
bool obs_android_replay_save_clip(int clip_seconds, const char *out_path);
bool obs_android_replay_get_stats(char *out_buf, size_t out_cap);
}
