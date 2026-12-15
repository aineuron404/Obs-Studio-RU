// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Movie;
import android.graphics.Paint;
import android.graphics.Rect;
import android.os.SystemClock;
import android.util.LruCache;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Bounded shared image cache, including software GIF animation for Canvas chat textures. */
final class NativeChatImages {
    private static final int MAX_BYTES = 4 * 1024 * 1024;
    private static final Object LOCK = new Object();
    private static final LruCache<String, Image> CACHE = new LruCache<String, Image>(20 * 1024 * 1024) {
        @Override protected int sizeOf(String key, Image image) { return image.cost; }
    };
    private static final LruCache<String, Long> RETRY_AFTER = new LruCache<>(256);
    private static final Map<String, Set<Runnable>> PENDING = new HashMap<>();
    private static final ExecutorService LOADER = IdleWorkers.pool(3, runnable -> {
        Thread thread = new Thread(runnable, "OBS-ChatImg"); thread.setDaemon(true); return thread;
    });

    static final class Image {
        final Bitmap bitmap;
        final Movie movie;
        final int width, height, cost;
        final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
        Image(Bitmap bitmap, Movie movie, int bytes) {
            this.bitmap = bitmap; this.movie = movie;
            width = movie != null ? movie.width() : bitmap.getWidth();
            height = movie != null ? movie.height() : bitmap.getHeight();
            cost = movie != null ? bytes + width * height * 16 : bitmap.getAllocationByteCount();
        }
        boolean animated() { return movie != null && movie.duration() > 0; }
        synchronized void draw(Canvas canvas, Rect bounds, long now) {
            if (movie == null) { canvas.drawBitmap(bitmap, null, bounds, paint); return; }
            int save = canvas.save();
            canvas.translate(bounds.left, bounds.top);
            canvas.scale((float) bounds.width() / width, (float) bounds.height() / height);
            movie.setTime((int) (now % Math.max(1, movie.duration())));
            movie.draw(canvas, 0, 0, paint);
            canvas.restoreToCount(save);
        }
    }

    static void trim(boolean critical) {
        synchronized (LOCK) { if (critical) CACHE.evictAll(); else CACHE.trimToSize(5 * 1024 * 1024); }
    }

    static Image get(String url, boolean circular, Runnable ready) {
        if (url == null || url.isEmpty()) return null;
        String key = (circular ? "c:" : "e:") + url;
        synchronized (LOCK) {
            Image image = CACHE.get(key);
            if (image != null) return image;
            Long retry = RETRY_AFTER.get(key);
            if (retry != null && SystemClock.uptimeMillis() < retry) return null;
            Set<Runnable> waiters = PENDING.get(key);
            if (waiters != null) { if (ready != null) waiters.add(ready); return null; }
            if (PENDING.size() >= 96) return null;
            waiters = new HashSet<>(); if (ready != null) waiters.add(ready); PENDING.put(key, waiters);
        }
        LOADER.execute(() -> fetch(key, url, circular));
        return null;
    }

    private static void fetch(String key, String url, boolean circular) {
        Image image = null; HttpURLConnection connection = null;
        try {
            URL endpoint = new URL(url);
            if (!"https".equals(endpoint.getProtocol()) && !"http".equals(endpoint.getProtocol())) return;
            connection = (HttpURLConnection) endpoint.openConnection();
            connection.setConnectTimeout(5000); connection.setReadTimeout(6000);
            connection.setRequestProperty("User-Agent", "Mozilla/5.0 OBS-Android");
            connection.setRequestProperty("Accept", "image/gif,image/png,image/webp,image/jpeg,*/*;q=0.5");
            if (connection.getResponseCode() != 200 || connection.getContentLengthLong() > MAX_BYTES) return;
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            try (InputStream input = connection.getInputStream()) {
                byte[] buffer = new byte[8192]; int count;
                while ((count = input.read(buffer)) != -1) {
                    if (bytes.size() + count > MAX_BYTES) return;
                    bytes.write(buffer, 0, count);
                }
            }
            byte[] data = bytes.toByteArray();
            BitmapFactory.Options options = new BitmapFactory.Options(); options.inJustDecodeBounds = true;
            BitmapFactory.decodeByteArray(data, 0, data.length, options);
            if (options.outWidth <= 0 || options.outHeight <= 0 || options.outWidth > 4096 || options.outHeight > 4096) return;
            boolean gif = data.length >= 6 && data[0] == 'G' && data[1] == 'I' && data[2] == 'F';
            if (!circular && gif && options.outWidth <= 512 && options.outHeight <= 512) {
                Movie movie = Movie.decodeByteArray(data, 0, data.length);
                if (movie != null) image = new Image(null, movie, data.length);
            }
            if (image == null) {
                options.inJustDecodeBounds = false; options.inSampleSize = 1;
                while (Math.max(options.outWidth, options.outHeight) / options.inSampleSize > 512) options.inSampleSize *= 2;
                Bitmap raw = BitmapFactory.decodeByteArray(data, 0, data.length, options);
                if (raw != null) {
                    Bitmap processed = circular ? NativeChatRenderer.makeCircularAvatar(raw, 256)
                        : NativeChatRenderer.downscaleIfNeeded(raw, 256);
                    if (processed != raw) raw.recycle();
                    image = new Image(processed, null, 0);
                }
            }
        } catch (Exception ignored) {
        } finally {
            if (connection != null) connection.disconnect();
            Set<Runnable> waiters;
            synchronized (LOCK) {
                if (image != null) { CACHE.put(key, image); RETRY_AFTER.remove(key); }
                else RETRY_AFTER.put(key, SystemClock.uptimeMillis() + 30000);
                waiters = PENDING.remove(key);
            }
            if (waiters != null) for (Runnable callback : waiters) callback.run();
        }
    }
    private NativeChatImages() { }
}
