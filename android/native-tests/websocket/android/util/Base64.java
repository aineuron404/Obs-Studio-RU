package android.util;
public final class Base64 {
    public static final int DEFAULT = 0;
    public static final int NO_WRAP = 2;
    public static String encodeToString(byte[] bytes, int flags) { return java.util.Base64.getEncoder().encodeToString(bytes); }
    public static byte[] decode(String str, int flags) { return java.util.Base64.getMimeDecoder().decode(str); }
}
