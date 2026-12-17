// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

import android.os.Handler;
import android.os.Looper;

/** Drain on each notification, but hand off at most one fresh image per slot.
 * All ownership changes, including cancellation, run on the reader handler. */
final class LatestImagePump implements Runnable {
    interface Consumer { void deliver(GpuImageLease lease, long timestamp); }
    private final Handler handler;
    private final Consumer consumer;
    private final java.util.function.LongSupplier clock;
    private final FrameCadence cadence = new FrameCadence();
    private GpuImageLease pending;
    private long timestamp, interval;
    private volatile boolean closed;

    LatestImagePump(Handler handler, Consumer consumer) {
        this(handler, consumer, System::nanoTime);
    }

    LatestImagePump(Handler handler, Consumer consumer, java.util.function.LongSupplier clock) {
        this.handler = handler;
        this.consumer = consumer;
        this.clock = clock;
    }

    void offer(GpuImageLease image, long now, long period) {
        if (closed) { image.close(); return; }
        boolean scheduled = pending != null;
        if (scheduled) pending.close();
        pending = image;
        timestamp = now;
        if (!scheduled || interval != period) {
            if (scheduled) handler.removeCallbacks(this);
            interval = period;
            run();
        }
    }

    @Override public void run() {
        if (pending == null) return;
        if (closed) { discard(); return; }
        long wait = cadence.delayNs(clock.getAsLong(), interval);
        if (wait > 0) {
            if (!handler.postDelayed(this, (wait + 999_999L) / 1_000_000L)) discard();
            return;
        }
        try (GpuImageLease image = pending) {
            pending = null;
            consumer.deliver(image, timestamp);
        }
    }

    void close() {
        closed = true;
        if (Looper.myLooper() == handler.getLooper()) discard();
        else handler.post(this::discard);
    }

    private void discard() {
        handler.removeCallbacks(this);
        if (pending != null) pending.close();
        pending = null;
    }
}
