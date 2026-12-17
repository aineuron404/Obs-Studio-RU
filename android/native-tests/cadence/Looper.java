// SPDX-License-Identifier: GPL-2.0-or-later
package android.os;

public final class Looper {
    private static final Looper current = new Looper();
    public static Looper myLooper() { return current; }
}
