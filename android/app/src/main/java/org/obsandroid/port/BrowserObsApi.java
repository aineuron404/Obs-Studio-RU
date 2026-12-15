// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.BooleanSupplier;
import org.json.JSONArray;
import org.json.JSONObject;

/** READ_USER compatibility only: pages receive no credentials, paths, or OBS control methods. */
final class BrowserObsApi {
    static void install(FirefoxPage view, BooleanSupplier alive, String script) {
        AtomicInteger pending = new AtomicInteger();
        view.apiScript = script;
        view.query = (message, reply) -> {
                if (!alive.getAsBoolean() || message == null || message.length() > 128) return;
                if (pending.incrementAndGet() > 16) { pending.decrementAndGet(); return; }
                final int id;
                try { id = new JSONObject(message).getInt("id"); }
                catch (Exception invalid) { pending.decrementAndGet(); return; }
                EngineRuntime.EXECUTOR.execute(() -> {
                    try {
                        JSONObject state = new JSONObject(NativeBridge.remoteGetState());
                        JSONObject status = new JSONObject().put("streaming", state.optBoolean("streaming"))
                            .put("recording", state.optBoolean("recording")).put("recordingPaused", false)
                            .put("replaybuffer", state.optBoolean("replayActive")).put("virtualcam", false);
                        JSONObject scene = new JSONObject().put("name", state.optString("programScene", ""))
                            .put("width", state.optInt("baseW", 1920)).put("height", state.optInt("baseH", 1080));
                        JSONObject data = new JSONObject().put("status", status).put("scene", scene)
                            .put("scenes", state.optJSONArray("scenes") != null ? state.optJSONArray("scenes") : new JSONArray())
                            .put("transition", state.optString("transitionName", ""));
                        String result = new JSONObject().put("id", id).put("data", data).toString();
                        view.post(() -> { if (alive.getAsBoolean()) reply.accept(result); });
                    } catch (Exception ignored) { }
                    finally { pending.decrementAndGet(); }
                });
        };
    }
    private BrowserObsApi() {}
}
