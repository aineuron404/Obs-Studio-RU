// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.system.Os;
import android.util.Log;
import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.concurrent.atomic.AtomicBoolean;
import org.json.JSONObject;

/** Headless media checks in a separate regression process with synthetic files only. */
public final class MediaPreviewReceiver extends BroadcastReceiver {
    private static final AtomicBoolean running = new AtomicBoolean();
    private static native String runMediaProbe(String files);

    @Override public void onReceive(Context context, Intent intent) {
        if (!"org.obsandroid.port.egmtest".equals(context.getPackageName()) ||
                !running.compareAndSet(false, true)) return;
        Context app = context.getApplicationContext();
        PendingResult pending = goAsync();
        new Thread(() -> {
            boolean started = false;
            File base = new File(app.getFilesDir(), "media-probe");
            String result;
            try {
                ObsHost.prepareObsAssets(app);
                File cfg = Files.createTempDirectory(base.toPath(), "studio-").toFile();
                Os.symlink(new File(app.getFilesDir(), "obs-modules").getAbsolutePath(),
                        new File(cfg, "obs-modules").getAbsolutePath());
                String data = new File(app.getFilesDir(), "obs-data").getAbsolutePath();
                String libs = app.getApplicationInfo().nativeLibraryDir;
                NativeBridge.configurePaths(cfg.getAbsolutePath(), data, libs);
                NativeBridge.reopenSession();
                NativeBridge.setAppForeground(true);
                started = NativeBridge.flutterStartEngine(cfg.getAbsolutePath(), data, libs);
                if (!started) throw new IllegalStateException("Media test engine failed to start");
                result = runMediaProbe(base.getAbsolutePath());
            } catch (Throwable error) {
                result = "{\"error\":" + JSONObject.quote(error.toString()) + "}";
            }
            try {
                if (started) NativeBridge.flutterStopEngine();
                File tmp = new File(base, "result.tmp");
                Files.write(tmp.toPath(), result.getBytes(StandardCharsets.UTF_8));
                Os.rename(tmp.getAbsolutePath(), new File(base, "result.json").getAbsolutePath());
            } catch (Throwable error) {
                Log.e("MediaPreview", "Media probe failed", error);
            } finally {
                running.set(false);
                pending.finish();
            }
        }, "MediaPreview").start();
    }
}
