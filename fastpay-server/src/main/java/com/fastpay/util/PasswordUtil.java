package com.fastpay.util;

import cn.hutool.crypto.SecureUtil;
import org.springframework.security.crypto.bcrypt.BCryptPasswordEncoder;

import java.util.regex.Pattern;

/**
 * Password hashing and legacy-hash compatibility helpers.
 */
public final class PasswordUtil {

    private static final BCryptPasswordEncoder BCRYPT = new BCryptPasswordEncoder();
    private static final Pattern LEGACY_MD5 = Pattern.compile("^[a-fA-F0-9]{32}$");

    private PasswordUtil() {
    }

    public static String encode(String rawPassword) {
        return BCRYPT.encode(rawPassword);
    }

    public static boolean matches(String rawPassword, String storedHash) {
        if (rawPassword == null || storedHash == null) {
            return false;
        }
        if (isLegacyHash(storedHash)) {
            return SecureUtil.md5(rawPassword).equalsIgnoreCase(storedHash);
        }
        return BCRYPT.matches(rawPassword, storedHash);
    }

    public static boolean isLegacyHash(String storedHash) {
        return storedHash != null && LEGACY_MD5.matcher(storedHash).matches();
    }
}
