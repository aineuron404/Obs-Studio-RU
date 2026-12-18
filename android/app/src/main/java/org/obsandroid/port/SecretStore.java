// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

import android.util.Base64;
import android.util.Log;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.security.KeyStore;
import java.security.spec.AlgorithmParameterSpec;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/**
 * Encrypts small credentials (OBS PC Remote & ONVIF PTZ passwords) at rest using an AES-256-GCM
 * key stored in AndroidKeyStore. Transparently reads legacy unencrypted values for seamless migration
 * and degrades safely in host JVM unit tests where AndroidKeyStore is absent.
 */
final class SecretStore {
    private static final String TAG = "ObsSecretStore";
    private static final String KEY_ALIAS = "obs_android_credentials_v1";
    private static final String PREFIX = "enc:v1:";
    private static final int GCM_TAG_BITS = 128;
    private static final int GCM_IV_BYTES = 12;

    private static SecretKey getOrCreateKey() {
        try {
            KeyStore ks = KeyStore.getInstance("AndroidKeyStore");
            ks.load(null);
            if (ks.containsAlias(KEY_ALIAS)) {
                KeyStore.Entry entry = ks.getEntry(KEY_ALIAS, null);
                if (entry instanceof KeyStore.SecretKeyEntry) {
                    return ((KeyStore.SecretKeyEntry) entry).getSecretKey();
                }
            }
            // Use reflection for KeyGenParameterSpec so host JVM unit tests compile without android.jar.
            Class<?> builderCls = Class.forName("android.security.keystore.KeyGenParameterSpec$Builder");
            Constructor<?> ctor = builderCls.getConstructor(String.class, int.class);
            // PURPOSE_ENCRYPT (1) | PURPOSE_DECRYPT (2) = 3
            Object builder = ctor.newInstance(KEY_ALIAS, 3);
            Method setBlockModes = builderCls.getMethod("setBlockModes", String[].class);
            Method setEncryptionPaddings = builderCls.getMethod("setEncryptionPaddings", String[].class);
            Method setKeySize = builderCls.getMethod("setKeySize", int.class);
            Method build = builderCls.getMethod("build");
            setBlockModes.invoke(builder, (Object) new String[]{"GCM"});
            setEncryptionPaddings.invoke(builder, (Object) new String[]{"NoPadding"});
            setKeySize.invoke(builder, 256);
            AlgorithmParameterSpec spec = (AlgorithmParameterSpec) build.invoke(builder);

            KeyGenerator kg = KeyGenerator.getInstance("AES", "AndroidKeyStore");
            kg.init(spec);
            return kg.generateKey();
        } catch (Throwable t) {
            Log.w(TAG, "AndroidKeyStore unavailable: " + t.getMessage());
            return null;
        }
    }

    private static boolean isAndroidRuntime() {
        String vm = System.getProperty("java.vm.name", "");
        String vendor = System.getProperty("java.vendor", "");
        return (vm != null && vm.toLowerCase(java.util.Locale.US).contains("dalvik"))
                || (vendor != null && vendor.toLowerCase(java.util.Locale.US).contains("android"));
    }

    static String encrypt(String plaintext) {
        if (plaintext == null || plaintext.isEmpty()) return "";
        if (plaintext.startsWith(PREFIX)) return plaintext;
        SecretKey key = getOrCreateKey();
        if (key == null) {
            if (isAndroidRuntime()) {
                Log.e(TAG, "Refusing plaintext secret persistence because AndroidKeyStore is unavailable");
                return "";
            }
            return plaintext;
        }
        try {
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, key);
            byte[] iv = cipher.getIV();
            byte[] ct = cipher.doFinal(plaintext.getBytes(StandardCharsets.UTF_8));
            byte[] combined = new byte[iv.length + ct.length];
            System.arraycopy(iv, 0, combined, 0, iv.length);
            System.arraycopy(ct, 0, combined, iv.length, ct.length);
            return PREFIX + Base64.encodeToString(combined, Base64.NO_WRAP);
        } catch (Throwable t) {
            Log.e(TAG, "encrypt failed; refusing plaintext fallback: " + t.getMessage());
            return isAndroidRuntime() ? "" : plaintext;
        }
    }

    static String decrypt(String stored) {
        if (stored == null || stored.isEmpty()) return "";
        if (!stored.startsWith(PREFIX)) return stored; // Legacy plaintext migration path
        SecretKey key = getOrCreateKey();
        if (key == null) return "";
        try {
            byte[] combined = Base64.decode(stored.substring(PREFIX.length()), Base64.NO_WRAP);
            if (combined.length <= GCM_IV_BYTES) return "";
            byte[] iv = new byte[GCM_IV_BYTES];
            byte[] ct = new byte[combined.length - GCM_IV_BYTES];
            System.arraycopy(combined, 0, iv, 0, GCM_IV_BYTES);
            System.arraycopy(combined, GCM_IV_BYTES, ct, 0, ct.length);
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(GCM_TAG_BITS, iv));
            return new String(cipher.doFinal(ct), StandardCharsets.UTF_8);
        } catch (Throwable t) {
            Log.w(TAG, "decrypt failed: " + t.getMessage());
            return "";
        }
    }

    private SecretStore() {}
}
