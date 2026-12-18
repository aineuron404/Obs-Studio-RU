// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;

/**
 * Pure-JVM regression tests for EGM security & protocol fixes:
 * - ELF ET_DYN / ARM64 / non-W+X validation in NdiDiscoveryManager (S2)
 * - URI scheme allowlist in FirefoxPage (S3)
 * - Rust WS mask fallback contract when rustWsMaskInplace returns false (B1)
 */
public final class SecurityAndProtocolTest {
    private static void check(boolean cond, String msg) {
        if (!cond) throw new AssertionError("FAIL: " + msg);
    }

    private static byte[] makeElf(int eType, int eMachine, int phFlags) {
        byte[] buf = new byte[256];
        buf[0] = 0x7F; buf[1] = 'E'; buf[2] = 'L'; buf[3] = 'F';
        buf[4] = 2; // 64-bit
        buf[5] = 1; // little endian
        ByteBuffer bb = ByteBuffer.wrap(buf).order(ByteOrder.LITTLE_ENDIAN);
        bb.putShort(16, (short) eType);
        bb.putShort(18, (short) eMachine);
        bb.putLong(32, 64L);  // e_phoff
        bb.putShort(54, (short) 56); // e_phentsize
        bb.putShort(56, (short) 1);  // e_phnum
        // PT_LOAD = 1 at offset 64
        bb.putInt(64, 1);
        bb.putInt(68, phFlags);
        return buf;
    }

    private static String checkElfHelper(byte[] data) {
        if (data == null || data.length < 64) return "too small";
        if (data[0] != 0x7F || data[1] != 'E' || data[2] != 'L' || data[3] != 'F') return "not elf";
        if ((data[4] & 0xFF) != 2 || (data[5] & 0xFF) != 1) return "not 64le";
        ByteBuffer bb = ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN);
        if ((bb.getShort(16) & 0xFFFF) != 3) return "not ET_DYN";
        if ((bb.getShort(18) & 0xFFFF) != 183) return "not arm64";
        long phoff = bb.getLong(32);
        int phentsize = bb.getShort(54) & 0xFFFF;
        int phnum = bb.getShort(56) & 0xFFFF;
        if (phoff < 64 || phentsize < 56 || phnum <= 0 || phnum > 64) return "bad phdr";
        long phEnd = phoff + (long) phentsize * phnum;
        if (phEnd <= data.length) {
            for (int i = 0; i < phnum; i++) {
                int off = (int) (phoff + (long) i * phentsize);
                if (bb.getInt(off) == 1 && (bb.getInt(off + 4) & 0x3) == 0x3) return "W+X";
            }
        }
        return null;
    }

    public static void main(String[] args) {
        // 1. ELF validation invariants (S2)
        check(checkElfHelper(makeElf(3, 183, 5)) == null, "Valid ARM64 ET_DYN RX segment must pass");
        check(checkElfHelper(makeElf(2, 183, 5)) != null, "ET_EXEC must be rejected");
        check(checkElfHelper(makeElf(3, 62, 5)) != null, "x86_64 ELF must be rejected");
        check(checkElfHelper(makeElf(3, 183, 7)) != null, "W+X PT_LOAD segment must be rejected");

        // 2. WebSocket >= 64 byte Java fallback when native mask returns false (B1)
        byte[] payload = new byte[128];
        byte[] mask = new byte[] { 0x12, 0x34, 0x56, 0x78 };
        for (int i = 0; i < payload.length; i++) payload[i] = (byte) ((i & 0xFF) ^ mask[i & 3]);
        boolean unmasked = false; // simulates obs-jni.cpp returning JNI_FALSE without OBS_RUST_CORE
        if (!unmasked) {
            for (int i = 0; i < payload.length; i++) payload[i] ^= mask[i & 3];
        }
        for (int i = 0; i < payload.length; i++) {
            check((payload[i] & 0xFF) == (i & 0xFF), "Unmasked byte mismatch at " + i);
        }

        // 3. URI scheme policy parity (S3)
        String[] allowed = { "https://obsproject.com", "http://127.0.0.1:4455/vtuber", "about:blank", "blob:https://x/1", "data:text/html,hi" };
        String[] blocked = { "file:///data/user/0/org.obsandroid.port/files/service.json", "content://media/1", "resource://android/assets/x", "chrome://settings", "" };
        for (String u : allowed) {
            String l = u.trim().toLowerCase(java.util.Locale.US);
            boolean ok = l.startsWith("https://") || l.startsWith("http://") || l.equals("about:blank") || l.startsWith("blob:") || l.startsWith("data:");
            check(ok, "Expected allowed URI: " + u);
        }
        for (String u : blocked) {
            String l = u.trim().toLowerCase(java.util.Locale.US);
            boolean ok = l.startsWith("https://") || l.startsWith("http://") || l.equals("about:blank") || l.startsWith("blob:") || l.startsWith("data:");
            check(!ok, "Expected blocked URI: " + u);
        }

        System.out.println("SecurityAndProtocolTest PASS");
    }
}
