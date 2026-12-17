// SPDX-License-Identifier: GPL-2.0-or-later
#pragma once
#include <chrono>
#include <condition_variable>
#include <mutex>

// Only used by the MPEG-TS sender thread. RTMP already retries inside libobs.
class MobileReconnect {
    unsigned failures = 0;
    inline static std::mutex route_mutex;
    inline static std::condition_variable routes;
    inline static unsigned generation = 0;
public:
    static void routeAvailable() {
        { std::lock_guard<std::mutex> lock(route_mutex); ++generation; }
        routes.notify_all();
    }
    static void stopping() {
        std::lock_guard<std::mutex> lock(route_mutex);
        routes.notify_all();
    }
    void sentVideo() { failures = 0; }
    unsigned nextDelayMs() {
        const unsigned delay = 1200u << failures;
        if (failures < 3) ++failures;
        return delay;
    }
    template<class Output> void wait(Output *out) {
        std::unique_lock<std::mutex> lock(out->q_mutex);
        out->recovering = true;
        out->queue.clear();
        out->waiting_for_keyframe = true;
        std::unique_lock<std::mutex> route(route_mutex);
        auto current = generation;
        lock.unlock();
        routes.wait_for(route, std::chrono::milliseconds(nextDelayMs()),
                        [&] { return generation != current || !out->running.load(); });
        if (current != generation) failures = 0;
    }
};
