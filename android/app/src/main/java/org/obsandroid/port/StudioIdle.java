// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Log;

/** Foreground Qt preview only. Never change an encoder or the video configuration. */
final class StudioIdle {
    private static final Handler main = new Handler(Looper.getMainLooper());
    static final int PREVIEW_FPS = 5;
    private static final long TIMEOUT = 12000;
    private static boolean visible;
    private static volatile boolean idle;
    private static long lastInput;
    private static final Runnable check = StudioIdle::check;

    static boolean active() { return idle; }

    static void visible(boolean value) {
        visible = value;
        main.removeCallbacks(check);
        change(false);
        if (visible) {
            lastInput = SystemClock.uptimeMillis();
            main.postDelayed(check, TIMEOUT);
        }
    }

    static void interact() {
        if (!visible) return;
        lastInput = SystemClock.uptimeMillis();
        if (idle) change(false);
    }

    static void outputStarting() {
        if (Looper.myLooper() == Looper.getMainLooper()) interact();
        else main.postAtFrontOfQueue(StudioIdle::interact);
    }

    private static void check() {
        if (!visible) return;
        long remaining = TIMEOUT - (SystemClock.uptimeMillis() - lastInput);
        if (remaining > 0) {
            main.postDelayed(check, remaining);
            return;
        }
        boolean busy = CaptureService.outputBusy() || FloatingSceneOverlay.isExpanded();
        change(!busy);
        // Catch remote/plugin operations that do not send a Qt keepalive.
        main.postDelayed(check, busy ? 2000 : 500);
    }

    private static void change(boolean next) {
        if (idle == next) return;
        idle = next;
        ThermalController.refreshPreview();
        CaptureService.pacePreview(next);
        CustomBrowserDockManager.previewIdle(next);
        Log.i("ObsStudioIdle", "idle=" + next + " preview=" + ThermalController.previewFpsLimit());
    }
}
