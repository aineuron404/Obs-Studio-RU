// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

import android.app.Activity;
import android.os.Bundle;
import android.system.Os;
import android.widget.TextView;
import java.io.File;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.concurrent.atomic.AtomicBoolean;
import org.json.JSONObject;

/** Isolated test of the same source catalog and renderer used by both mobile UIs. */
public final class VisualSourcePluginTestActivity extends Activity {
    private static native String runProbe(String files, String url);
    private static native String measureAlpha(android.graphics.Bitmap bitmap, boolean paired);
    private static final AtomicBoolean magenta = new AtomicBoolean();
    public static void setWebFixtureColor(boolean value) { magenta.set(value); }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        TextView label = new TextView(this);
        label.setText("Verificando Waveform y HTML Source con datos aislados…");
        setContentView(label);
        ObsHost.setActiveActivity(this);
        LiveGraphicsManager.init(this);
        new Thread(() -> {
            JSONObject report = new JSONObject();
            ServerSocket server = null;
            boolean started = false;
            try {
                server = new ServerSocket(0, 8, java.net.InetAddress.getByName("127.0.0.1"));
                final ServerSocket fixture = server;
                new Thread(() -> {
                    while (!fixture.isClosed()) try (Socket client = fixture.accept()) {
                        client.setSoTimeout(2000);
                        java.io.BufferedReader input = new java.io.BufferedReader(new java.io.InputStreamReader(client.getInputStream(), StandardCharsets.UTF_8));
                        String line;
                        while ((line = input.readLine()) != null && !line.isEmpty()) { }
                        String html = "<div style='width:200px;height:100px;background:" + (magenta.get() ? "#ff00ff" : "#00ff00") + "'></div>";
                        byte[] body = html.getBytes(StandardCharsets.UTF_8);
                        client.getOutputStream().write(("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: " + body.length + "\r\nConnection: close\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
                        client.getOutputStream().write(body);
                    } catch (Exception ignored) { }
                }, "HTML-fixture").start();
                ObsHost.prepareObsAssets(this);
                File isolated = new File(getFilesDir(), "visual-source-test-" + System.currentTimeMillis());
                if (!isolated.mkdirs()) throw new IllegalStateException("Cannot create isolated test files");
                Os.symlink(new File(getFilesDir(), "obs-modules").getAbsolutePath(), new File(isolated, "obs-modules").getAbsolutePath());
                NativeBridge.configurePaths(isolated.getAbsolutePath(), new File(getFilesDir(), "obs-data").getAbsolutePath(), getApplicationInfo().nativeLibraryDir);
                NativeBridge.reopenSession();
                NativeBridge.registerBrowserHost(BrowserSourceManager.class);
                NativeBridge.registerGraphicsHost(LiveGraphicsManager.class);
                NativeBridge.registerChatHost(NativeChatManager.class);
                NativeBridge.registerActivityHost(EgmRegressionActivity.class);
                started = NativeBridge.flutterStartEngine(isolated.getAbsolutePath(), new File(getFilesDir(), "obs-data").getAbsolutePath(), getApplicationInfo().nativeLibraryDir);
                if (!started) throw new IllegalStateException("Engine did not start");
                JSONObject timing = new JSONObject();
                for (boolean paired : new boolean[]{false, true}) {
                    android.graphics.Bitmap bitmap = android.graphics.Bitmap.createBitmap(720, paired ? 2560 : 1280,
                            android.graphics.Bitmap.Config.ARGB_8888);
                    try {
                        timing.put(paired ? "paired" : "live", new JSONObject(measureAlpha(bitmap, paired)));
                    } finally { bitmap.recycle(); }
                }
                report.put("submit_720x1280_us", timing);
                String catalog = NativeBridge.flutterGetCatalog();
                if (!catalog.contains("phandasm_waveform_source") || !catalog.contains("html_source"))
                    throw new IllegalStateException("Sources missing from Flutter/Compose catalog: " + catalog);
                report = new JSONObject(runProbe(isolated.getAbsolutePath(), "http://127.0.0.1:" + server.getLocalPort() + "/document"));
                report.put("submit_720x1280_us", timing);
                report.put("mobile_catalog", true);
                String maps = new String(Files.readAllBytes(new File("/proc/self/maps").toPath()), StandardCharsets.UTF_8);
                if (maps.contains("libQt6")) throw new IllegalStateException("Mobile source plugins loaded Qt");
                report.put("no_qt_loaded", true);
            } catch (Throwable error) {
                try { report.put("pass", false).put("error", error.toString()); } catch (Exception ignored) { }
            } finally {
                if (started) NativeBridge.flutterStopEngine();
                BrowserSourceManager.destroyAll();
                if (server != null) try { server.close(); } catch (Exception ignored) { }
            }
            try { Files.write(new File(getFilesDir(), "visual-source-test.json").toPath(), report.toString(2).getBytes(StandardCharsets.UTF_8)); }
            catch (Exception error) { android.util.Log.e("VisualSourceTest", "Cannot write report", error); }
            final String result = report.toString();
            runOnUiThread(() -> label.setText(result));
        }, "Visual-source-test").start();
    }
}
