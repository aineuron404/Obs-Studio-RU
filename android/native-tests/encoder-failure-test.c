// SPDX-License-Identifier: GPL-2.0-or-later
// Run the libobs start and deferred failure paths with deterministic GPU/output doubles.
#include <stddef.h>
#include <stdbool.h>
#define __ANDROID__ 1
#define MAX_OUTPUT_VIDEO_ENCODERS 3
#define DARRAY_INVALID ((size_t)-1)
#define DARRAY(T) struct { size_t num; T array[4]; }
#define da_init(a) ((a).num = 0)
#define da_clear da_init
#define da_free da_init
#define da_push_back(a, p) ((a).array[(a).num++] = *(p))
#define os_atomic_load_bool(p) (*(p))
#define os_atomic_set_bool(p,v) (*(p) = (v))
#define pthread_mutex_lock(p) (++*(p))
#define pthread_mutex_unlock(p) (--*(p))
#define OBS_ENCODER_AUDIO 1
#define get_audio_info(...)
#define audio_output_connect(...)
#define get_video_info(...)
#define start_raw_video(...)
#define add_ready_encoder_group(...)
#define lcm(a,b) (b)
#define pause_reset(...)
#define encoder_active(e) ((e)->active)
#define obs_encoder_active encoder_active
#define set_encoder_active(e,b) ((e)->active = (b))
#define obs_encoder_get_last_error(e) ((e)->error)
#define obs_encoder_set_last_error(e,s) ((e)->error = (s))
#define obs_output_set_last_error(o,s) ((o)->error = (s))
#define gpu_encode_available(e) true
#define obs_encoder_start obs_encoder_start_internal
#define obs_encoder_release(e) (--(e)->refs)
#define obs_output_release(o) (--(o)->refs)
struct audio_convert_info { int unused; };
struct video_scale_info { int unused; };
typedef int encoded_callback_t;
struct encoder_callback { bool first; int new_packet; void *param; };
struct group {
    int mutex, frame_rate_divisors_lcm, num_encoders_started;
    struct { int num; } encoders;
};
struct context { void *data; };
typedef struct obs_encoder {
    struct context context;
    struct { int type; } info;
    struct group *encoder_group;
    int media, frame_rate_divisor, init_mutex, callbacks_mutex, cur_pts, refs;
    bool active, initialized, paused, gpu_error_pending, reject;
    DARRAY(struct encoder_callback) callbacks;
    const char *error;
} obs_encoder_t;
typedef struct obs_output {
    struct context context;
    struct { void (*encoded_packet)(void *, void *); } info;
    obs_encoder_t *video_encoders[MAX_OUTPUT_VIDEO_ENCODERS];
    int interleaved_mutex, stops, refs;
    bool data_active;
    const char *error;
} obs_output_t;
static int connections, notifications;
static bool start_gpu_encode(obs_encoder_t *e) {
    if (e->reject) return false;
    ++connections;
    return true;
}
static void obs_encoder_shutdown(obs_encoder_t *e) { e->context.data = NULL; }
static size_t get_callback_idx(obs_encoder_t *e, int cb, void *p) {
    for (size_t i = 0; i < e->callbacks.num; i++)
        if (e->callbacks.array[i].param == p && e->callbacks.array[i].new_packet == cb) return i;
    return DARRAY_INVALID;
}
static void obs_encoder_stop(obs_encoder_t *e, int cb, void *p) {
    size_t i = get_callback_idx(e, cb, p);
    if (i == DARRAY_INVALID) { connections = -100; return; }
    e->callbacks.array[i] = e->callbacks.array[--e->callbacks.num];
    if (!e->callbacks.num) { --connections; e->active = false; }
}
static obs_output_t *obs_output_get_ref(obs_output_t *out) { ++out->refs; return out; }
static void obs_output_force_stop(obs_output_t *out) { ++out->stops; }
static void packet(void *unused, void *data) { if (!data) ++notifications; }

#include "encoder-failure-functions.h"

#define CHECK(expr) do { if (!(expr)) return __LINE__; } while (0)
static obs_encoder_t a, b;
static obs_output_t live, record;
int main(void) {
    a.context.data = &a;
    b.context.data = &b;
    a.media = b.media = 1;
    a.initialized = b.initialized = true;
    live.video_encoders[0] = &a;
    live.video_encoders[2] = &b;
    b.reject = true;
    CHECK(!start_video_encoders(&live, 1));
    CHECK(!connections && !a.active && !b.active && !a.callbacks.num && !b.callbacks.num);
    CHECK(live.error && !b.initialized && !b.context.data);
    record.video_encoders[0] = &a;
    CHECK(start_video_encoders(&record, 1));
    b.context.data = &b;
    CHECK(!start_video_encoders(&live, 1));
    CHECK(connections == 1 && a.active && a.callbacks.num == 1);
    b.context.data = &b;
    b.initialized = true;
    b.reject = false;
    CHECK(start_video_encoders(&live, 1));
    CHECK(connections == 2 && a.callbacks.num == 2 && b.callbacks.num == 1);
    live.data_active = record.data_active = true;
    live.info.encoded_packet = record.info.encoded_packet = packet;
    a.gpu_error_pending = true;
    a.refs = 1;
    android_stop_failed_gpu(&a);
    CHECK(live.stops == 1 && record.stops == 1 && notifications == 2);
    CHECK(!a.refs && !live.refs && !record.refs && !a.init_mutex && !a.callbacks_mutex);
    a.gpu_error_pending = false;
    a.refs = 1;
    android_stop_failed_gpu(&a);
    CHECK(!a.refs && notifications == 2 && live.stops == 1 && record.stops == 1);
    return 0;
}
