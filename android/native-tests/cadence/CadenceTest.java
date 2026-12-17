// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

import android.os.Handler;

final class GpuImageLease implements AutoCloseable {
    static int live;
    boolean closed;
    GpuImageLease() { ++live; }
    public void close() {
        if (closed) throw new AssertionError("double release");
        closed = true;
        --live;
    }
}

public final class CadenceTest {
    private static void check(boolean ok, String why) {
        if (!ok) throw new AssertionError(why);
    }

    private static void simulate(int hz, long period, boolean jitter) {
        Handler h = new Handler();
        long start = h.now;
        long[] last = {0};
        int[] frames = {0};
        LatestImagePump pump = new LatestImagePump(h, (image, timestamp) -> {
            check(!image.closed && timestamp > last[0], "image ownership or timestamp");
            last[0] = timestamp;
            frames[0]++;
        }, () -> h.now);
        for (int i = 0; i < hz * 60; i++) {
            h.advance(start + i * 1_000_000_000L / hz + (jitter ? (i % 5) * 350_000L : 0));
            pump.offer(new GpuImageLease(), h.now, period);
            check(GpuImageLease.live <= 1, "unbounded queue");
        }
        long finalUpdate = h.now;
        h.advance(start + 60_000_000_000L - 1);
        long expected = Math.round(60_000_000_000.0 / period);
        check(Math.abs(expected - frames[0]) <= 1, "expected " + expected + " got " + frames[0]);
        h.advance(h.now + 5_000_000_000L);
        check(last[0] == finalUpdate && GpuImageLease.live == 0, "lost static update");
        int before = frames[0];
        pump.offer(new GpuImageLease(), h.now, period);
        pump.offer(new GpuImageLease(), h.now + 1, period);
        check(frames[0] == before + 1, "burst after pause");
        pump.close();
        pump.offer(new GpuImageLease(), h.now + 2, period);
        check(h.timer == null && GpuImageLease.live == 0, "leak on close");
    }

    public static void main(String[] args) {
        long p = FrameCadence.FPS_30;
        for (int hz : new int[]{60, 90, 120})
            for (long period : new long[]{p, 1_000_000_000L / 60, 1_000_000_000L / 24, 1_001_000_000_000L / 30000})
                for (boolean jitter : new boolean[]{false, true}) simulate(hz, period, jitter);
        check(FrameCadence.screenPeriod(p / 2, true) == p, "eco");
        check(FrameCadence.screenPeriod(p / 2, false) == p / 2, "60 fps");
        check(FrameCadence.cameraAt30(p, true, false, false), "normal");
        check(!FrameCadence.cameraAt30(p, true, true, false), "manual");
        check(!FrameCadence.cameraAt30(p, true, false, true), "tracking");
        check(!FrameCadence.cameraAt30(p / 2, true, false, false), "60 fps output");
        check(!FrameCadence.cameraAt30(p, false, false, false), "preview");
        Handler h = new Handler();
        LatestImagePump pump = new LatestImagePump(h, (image, timestamp) -> {}, () -> h.now);
        pump.offer(new GpuImageLease(), h.now, p);
        pump.offer(new GpuImageLease(), h.now, p);
        pump.offer(new GpuImageLease(), h.now, p / 2);
        check(h.timer == null && GpuImageLease.live == 0, "period change");
        h.stopped = true;
        pump.offer(new GpuImageLease(), h.now, p / 2);
        check(GpuImageLease.live == 0, "worker shutdown");
        System.out.println("CADENCE_PASS 24 simulations, camera exemptions, latest frame, pause and close");
    }
}
