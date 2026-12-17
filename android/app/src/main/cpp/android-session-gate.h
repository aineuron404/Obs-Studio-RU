// SPDX-License-Identifier: GPL-2.0-or-later
#pragma once
#include <atomic>
#include <shared_mutex>
#include <mutex>

// Process-lifetime gate: Android producers can outlive Qt's event loop. Closing
// waits for in-flight deliveries before OBS starts destroying its mutexes.
struct AndroidSessionGate {
    enum State : int { kOpen = 0, kQuiescing = 1, kClosed = 2 };

    std::shared_mutex mutex;
    std::atomic<bool> open{true};
    std::atomic<int> state{kOpen};

    bool close() {
        const int prev = state.exchange(kClosed, std::memory_order_acq_rel);
        open.store(false, std::memory_order_release);
        std::unique_lock<std::shared_mutex> drain(mutex);
        return prev == kOpen;
    }
    bool try_close() {
        int expected = kOpen;
        if (!state.compare_exchange_strong(expected, kQuiescing, std::memory_order_acq_rel, std::memory_order_acquire)) {
            return false;
        }
        open.store(false, std::memory_order_release);
        std::unique_lock<std::shared_mutex> drain(mutex, std::try_to_lock);
        if (drain.owns_lock()) {
            state.store(kClosed, std::memory_order_release);
            return true;
        }
        int quiescing = kQuiescing;
        if (state.compare_exchange_strong(quiescing, kOpen, std::memory_order_acq_rel, std::memory_order_acquire)) {
            open.store(true, std::memory_order_release);
        }
        return false;
    }
    void reopen() {
        std::unique_lock<std::shared_mutex> drain(mutex);
        state.store(kOpen, std::memory_order_release);
        open.store(true, std::memory_order_release);
    }
};
inline AndroidSessionGate &android_session_gate()
{
    static auto *gate = new AndroidSessionGate;
    return *gate;
}
struct AndroidCallbackScope {
    std::shared_lock<std::shared_mutex> lock;
    bool accepted{};
    AndroidCallbackScope() : AndroidCallbackScope(android_session_gate()) {}
    explicit AndroidCallbackScope(AndroidSessionGate &gate) : lock(gate.mutex, std::defer_lock) {
        if (gate.state.load(std::memory_order_acquire) != AndroidSessionGate::kOpen) return;
        lock.lock();
        accepted = gate.state.load(std::memory_order_acquire) == AndroidSessionGate::kOpen;
        if (!accepted) lock.unlock();
    }
    explicit operator bool() const { return accepted; }
};
inline bool android_session_close()
{
    // Reject new entrants before waiting for callbacks already holding a lock.
    return android_session_gate().close();
}
inline void android_session_reopen()
{
    android_session_gate().reopen();
}
