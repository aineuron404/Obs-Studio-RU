// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.SystemClock;
import android.util.Log;
import java.io.File;
import java.io.FileOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.TimeUnit;
import org.json.JSONObject;

/**
 * Isolated debug-only sampler for dual-output thermal tests (org.obsandroid.port.egmtest).
 * Records only numeric counters and boolean states, never raw configuration JSONs or secrets.
 */
public final class ThermalTelemetryReceiver extends BroadcastReceiver {
    private static final String TAG = "ObsThermalTelemetry";
    private static final String ISOLATED_PKG = "org.obsandroid.port.egmtest";
    private static final Object LOCK = new Object();
    private static ScheduledExecutorService sExec;
    private static ScheduledFuture<?> sTask;
    private static File sOutputFile;

    private static boolean isLoopbackRtmp(String url) {
        if (url == null) return false;
        String trimmed = url.trim().toLowerCase(java.util.Locale.US);
        return trimmed.startsWith("rtmp://127.0.0.1:") || trimmed.startsWith("rtmp://localhost:");
    }

    private static void appendSample(File outFile) {
        try {
            String compactRaw = NativeBridge.flutterGetStateCompact();
            if (compactRaw == null || compactRaw.isEmpty()) return;
            JSONObject st = new JSONObject(compactRaw);
            JSONObject vStats = null;
            String msRaw = NativeBridge.flutterGetMultistream();
            if (msRaw != null && !msRaw.isEmpty()) {
                JSONObject ms = new JSONObject(msRaw);
                JSONObject vert = ms.optJSONObject("vertical");
                if (vert != null) vStats = vert.optJSONObject("stats");
            }
            JSONObject sample = new JSONObject();
            sample.put("ms", SystemClock.elapsedRealtime());
            sample.put("dock", CustomBrowserDockManager.hasVisibleDock());
            sample.put("dock_count", CustomBrowserDockManager.visibleDockCount());
            sample.put("fps", st.optDouble("fps", 0.0));
            sample.put("render_ms", st.optDouble("render_ms", 0.0));
            sample.put("streamSec", st.optLong("streamSec", 0L));
            sample.put("streaming", st.optBoolean("streaming", false));
            sample.put("reconnecting", st.optBoolean("reconnecting", false));
            sample.put("droppedFrames", st.optInt("droppedFrames", 0));
            sample.put("totalStreamFrames", st.optInt("totalStreamFrames", 0));
            sample.put("laggedFrames", st.optInt("laggedFrames", 0));
            sample.put("totalRenderedFrames", st.optInt("totalRenderedFrames", 0));
            sample.put("skippedFrames", st.optInt("skippedFrames", 0));
            sample.put("totalEncodedFrames", st.optInt("totalEncodedFrames", 0));
            sample.put("baseW", st.optInt("baseW", 0));
            sample.put("baseH", st.optInt("baseH", 0));
            sample.put("v_streaming", vStats != null && vStats.optBoolean("streaming", false));
            sample.put("v_stream_frames", vStats != null ? vStats.optInt("stream_frames", 0) : 0);
            sample.put("v_stream_dropped", vStats != null ? vStats.optInt("stream_dropped", 0) : 0);
            sample.put("v_vertical_width", vStats != null ? vStats.optInt("vertical_width", 0) : 0);
            sample.put("v_vertical_height", vStats != null ? vStats.optInt("vertical_height", 0) : 0);
            sample.put("v_stream_reconnecting", vStats != null && vStats.optBoolean("stream_reconnecting", false));
            byte[] line = (sample.toString() + "\n").getBytes(StandardCharsets.UTF_8);
            synchronized (LOCK) {
                if (sOutputFile != outFile) return;
                try (FileOutputStream fos = new FileOutputStream(outFile, true)) {
                    fos.write(line);
                }
            }
        } catch (Throwable t) {
            Log.w(TAG, "Sample failed: " + t.getMessage());
        }
    }

    private static void stopLocked() {
        if (sTask != null) {
            sTask.cancel(false);
            sTask = null;
        }
        sOutputFile = null;
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        if (context == null || intent == null || !ISOLATED_PKG.equals(context.getPackageName())) {
            return;
        }
        String cmd = intent.getStringExtra("cmd");
        if (cmd == null) cmd = "";
        if ("start".equals(cmd)) {
            int intervalMs = Math.max(500, Math.min(10000, intent.getIntExtra("interval_ms", 2000)));
            String fileName = intent.getStringExtra("file");
            if (fileName == null || fileName.isEmpty() || fileName.contains("/") || fileName.contains("\\") || fileName.contains("..")) {
                fileName = "thermal-obs.jsonl";
            }
            File outFile = new File(context.getFilesDir(), fileName);
            synchronized (LOCK) {
                stopLocked();
                if (outFile.exists()) outFile.delete();
                sOutputFile = outFile;
                if (sExec == null || sExec.isShutdown()) {
                    sExec = Executors.newSingleThreadScheduledExecutor(r -> {
                        Thread t = new Thread(r, "OBS-ThermalSample");
                        t.setDaemon(true);
                        return t;
                    });
                }
                sTask = sExec.scheduleAtFixedRate(() -> appendSample(outFile), 0, intervalMs, TimeUnit.MILLISECONDS);
            }
            Log.i(TAG, "Started thermal telemetry sampling every " + intervalMs + " ms");
            setResultCode(1);
        } else if ("stop".equals(cmd)) {
            synchronized (LOCK) {
                stopLocked();
            }
            Log.i(TAG, "Stopped thermal telemetry sampling");
            setResultCode(1);
        } else if ("start_both".equals(cmd) || "stop_all".equals(cmd)) {
            final String op = cmd;
            PendingResult pending = goAsync();
            new Thread(() -> {
                int code = 0;
                try {
                    if ("stop_all".equals(op)) {
                        NativeBridge.flutterMultistreamAction("{\"action\":\"stop_all\"}");
                        code = 1;
                    } else {
                        String settingsRaw = NativeBridge.flutterGetSettings();
                        String msRaw = NativeBridge.flutterGetMultistream();
                        JSONObject settings = new JSONObject(settingsRaw != null ? settingsRaw : "{}");
                        JSONObject ms = new JSONObject(msRaw != null ? msRaw : "{}");
                        JSONObject vert = ms.optJSONObject("vertical");
                        String mainServer = settings.optString("server", "");
                        String vertServer = vert != null ? vert.optString("server", "") : "";
                        if (!isLoopbackRtmp(mainServer) || !isLoopbackRtmp(vertServer)) {
                            Log.e(TAG, "Refusing to start non-loopback stream in thermal test");
                            code = 2;
                        } else {
                            String r1 = NativeBridge.flutterExecuteAction("{\"action\":\"start_stream\"}");
                            String r2 = NativeBridge.flutterMultistreamAction("{\"action\":\"start_vertical\"}");
                            boolean ok1 = new JSONObject(r1 != null ? r1 : "{}").optBoolean("ok", false);
                            boolean ok2 = new JSONObject(r2 != null ? r2 : "{}").optBoolean("ok", false);
                            code = (ok1 && ok2) ? 1 : 3;
                            Log.i(TAG, "Loopback dual stream start ok1=" + ok1 + " ok2=" + ok2);
                        }
                    }
                } catch (Throwable t) {
                    Log.e(TAG, "Stream control error: " + t.getMessage());
                    code = 4;
                } finally {
                    pending.setResultCode(code);
                    pending.finish();
                }
            }, "OBS-ThermalControl").start();
        }
    }
}
