// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;
import android.content.Context;
import android.media.AudioDeviceCallback;
import android.media.AudioDeviceInfo;
import android.media.AudioManager;
import android.os.Handler;
import android.os.Looper;

final class MonitorDevices extends AudioDeviceCallback {
    private static MonitorDevices watcher;
    private final AudioManager audio;
    private MonitorDevices(AudioManager a) { audio = a; }
    static synchronized void watch(Context app) {
        if (watcher != null) return;
        AudioManager m = app.getSystemService(AudioManager.class);
        if (m == null) return;
        watcher = new MonitorDevices(m);
        m.registerAudioDeviceCallback(watcher, new Handler(Looper.getMainLooper()));
        watcher.refresh();
    }
    private void refresh() {
        AudioDeviceInfo[] list = audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS);
        int[] ids = new int[list.length];
        String[] labels = new String[list.length];
        for (int i=0; i<list.length; ++i) {
            ids[i] = list[i].getId();
            labels[i] = list[i].getProductName()+" · "+list[i].getType()+" (#"+ids[i]+")";
        }
        NativeBridge.monitorDevices(ids,labels);
    }
    @Override public void onAudioDevicesAdded(AudioDeviceInfo[] d) { refresh(); }
    @Override public void onAudioDevicesRemoved(AudioDeviceInfo[] d) { refresh(); }
}
