// SPDX-License-Identifier: GPL-2.0-or-later
#include <whisper.h>
#include <string>
#include <cstdio>
#include <atomic>
#define EXPORT extern "C" __attribute__((visibility("default")))
EXPORT void *voice_open(const char *model) {
    auto cfg = whisper_context_default_params();
    cfg.use_gpu = false;
    return whisper_init_from_file_with_params(model, cfg);
}
EXPORT void voice_close(void *ctx) { whisper_free(static_cast<whisper_context *>(ctx)); }
EXPORT bool voice_decode(void *handle, const float *pcm, int samples, const char *lang,
                         char *text, size_t capacity, std::atomic<bool> *cancel) {
    auto *ctx = static_cast<whisper_context *>(handle);
    auto p = whisper_full_default_params(WHISPER_SAMPLING_GREEDY);
    p.language = lang;
    p.n_threads = 2;
    p.greedy.best_of = 1;
    p.no_context = true;
    p.single_segment = true;
    p.no_timestamps = true;
    p.suppress_nst = true;
    p.print_special = p.print_progress = p.print_realtime = p.print_timestamps = false;
    p.audio_ctx = 256;
    p.max_tokens = 64;
    p.abort_callback_user_data = cancel;
    p.abort_callback = [](void *v) { return static_cast<std::atomic<bool> *>(v)->load(); };
    if (whisper_full(ctx, p, pcm, samples) || whisper_full_n_segments(ctx) < 1 ||
        whisper_full_get_segment_no_speech_prob(ctx, 0) > .70f) return false;
    const char *line = whisper_full_get_segment_text(ctx, 0);
    if (!line || !*line) return false;
    int count = snprintf(text, capacity, "%s", line);
    return count > 0 && size_t(count) < capacity;
}
