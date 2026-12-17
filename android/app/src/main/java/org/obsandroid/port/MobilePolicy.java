// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

/** No Android dependencies. Limits auxiliary work, never the encoder clock. */
final class MobilePolicy {
    enum Profile { AUTO, ECO, BALANCED, PRO }

    static Profile automatic(long ramMiB, int cores, boolean lowRam, int mediaClass) {
        if (lowRam || (ramMiB > 0 && ramMiB <= 4096) || (cores > 0 && cores <= 4))
            return Profile.ECO;
        if (ramMiB >= 7600 && cores >= 8 && mediaClass >= 33) return Profile.PRO;
        return Profile.BALANCED;
    }

    // Only distinct forecast polls enter this history. Never extrapolate across sleep.
    private float last = Float.NaN;
    private long lastMs;
    private int rising;
    private boolean guarding;

    boolean poll(long nowMs, float forecast) {
        long dt = nowMs - lastMs;
        if (!Float.isFinite(forecast) || forecast < 0 || dt < 9000 || dt > 35000) {
            rising = 0;
            guarding = false;
        } else {
            float slope = (forecast - last) * 15000f / dt;
            rising = slope >= 0.025f ? Math.min(rising + 1, 2) : 0;
            if (forecast < 0.65f) guarding = false;
            else if (rising >= 2 && forecast + 2 * slope >= 0.85f) guarding = true;
        }
        last = Float.isFinite(forecast) && forecast >= 0 ? forecast : Float.NaN;
        lastMs = nowMs;
        return guarding;
    }

    static int preview(Profile profile, int status, boolean guard, boolean usb, ThermalBudget.StudioMode mode) {
        int base = ThermalBudget.studioPreviewFps(status, profile == Profile.ECO, usb, mode);
        if (usb) return base;
        int cap = profile == Profile.ECO ? 15 : profile == Profile.PRO ? 30 : 24;
        // Spend fewer cycles on the local monitor before skipping program frames.
        if (status == 2 && profile != Profile.ECO)
            cap = Math.min(cap, mode == ThermalBudget.StudioMode.MONITOR ? 8 : 12);
        return Math.min(base, guard ? 12 : cap);
    }

    static boolean canPreserveWebMotion(Profile profile, int status, boolean guard,
                                        boolean usb, ThermalBudget.StudioMode mode) {
        return status == 2 && profile != Profile.ECO && !guard && !usb
                && mode != ThermalBudget.StudioMode.IDLE;
    }

    static int browser(Profile profile, int status, boolean guard) {
        int cap = profile == Profile.ECO ? 15 : profile == Profile.PRO ? 60 : 30;
        return Math.min(ThermalBudget.browserFpsCap(status), guard ? Math.min(24, cap) : cap);
    }

    static String graphicForAction(String action) {
        if (action.startsWith("sb_")) return "scoreboard";
        if (action.startsWith("lt_")) return "lowerthird";
        if (action.startsWith("tm_")) return "timer";
        if (action.startsWith("bb_")) return "bible";
        if (action.startsWith("at_")) return "advanced_title";
        return null;
    }

    static int retryDelayMs(int failures) {
        return 250 << (Math.max(1, Math.min(5, failures)) - 1);
    }
}
