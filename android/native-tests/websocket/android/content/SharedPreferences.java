// SPDX-License-Identifier: GPL-2.0-or-later
package android.content;

public interface SharedPreferences {
    String getString(String key, String defValue);
    int getInt(String key, int defValue);
    Editor edit();
    interface Editor {
        Editor putString(String key, String value);
        Editor putInt(String key, int value);
        void apply();
    }
}
