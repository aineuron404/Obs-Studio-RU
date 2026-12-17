// SPDX-License-Identifier: GPL-2.0-or-later
package android.os;

/** Single worker with a controllable clock. Reject any duplicate timer. */
public final class Handler {
    public long now = 1_000_000_000_000L;
    public Runnable timer;
    public long due;
    public boolean stopped;
    public Looper getLooper() { return Looper.myLooper(); }
    public void removeCallbacks(Runnable r) { if (timer == r) timer = null; }
    public boolean post(Runnable r) { r.run(); return true; }
    public boolean postDelayed(Runnable r, long delayMs) {
        if (stopped) return false;
        if (timer != null || delayMs <= 0) throw new AssertionError("invalid timer");
        timer = r;
        due = now + delayMs * 1_000_000;
        return true;
    }
    public void advance(long until) {
        while (timer != null && due <= until) {
            now = due;
            Runnable task = timer;
            timer = null;
            task.run();
        }
        now = until;
    }
}
