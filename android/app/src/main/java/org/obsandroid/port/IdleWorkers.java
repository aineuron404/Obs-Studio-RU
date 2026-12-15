// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

import android.os.Handler;
import android.os.HandlerThread;
import java.util.concurrent.*;

/** Keep ordering for each producer, without retaining threads on class load. */
final class IdleWorkers {
    static ThreadPoolExecutor pool(int count, ThreadFactory factory) {
        ThreadPoolExecutor pool = new ThreadPoolExecutor(count, count, 30, TimeUnit.SECONDS,
                new LinkedBlockingQueue<>(), factory);
        pool.allowCoreThreadTimeOut(true);
        return pool;
    }
    private final String name;
    private Handler handler;
    IdleWorkers(String name) { this.name = name; }

    synchronized Handler handler() {
        if (handler == null) {
            HandlerThread thread = new HandlerThread(name);
            thread.start();
            handler = new Handler(thread.getLooper());
        }
        return handler;
    }

    // Raw handlers are leased to ImageReader and PixelCopy. Only retire once
    // their last owner has detached and all in-flight copies have completed.
    synchronized void releaseHandler() {
        if (handler != null) { handler.getLooper().quitSafely(); handler = null; }
    }

    void post(Runnable task) { postDelayed(task,0); }
    synchronized void postDelayed(Runnable task, long delay) {
        Handler h = handler();
        h.removeCallbacks(retire);
        h.postDelayed(task,delay);
        h.postDelayed(retire,30000);
    }
    synchronized void removeCallbacks(Runnable task) {
        if (handler != null) handler.removeCallbacks(task);
    }

    private final Runnable retire = new Runnable() {
        @Override public void run() {
            synchronized (IdleWorkers.this) {
                if (handler.hasMessages(0)) handler.postDelayed(this,30000);
                else { handler.getLooper().quitSafely(); handler = null; }
            }
        }
    };
}
