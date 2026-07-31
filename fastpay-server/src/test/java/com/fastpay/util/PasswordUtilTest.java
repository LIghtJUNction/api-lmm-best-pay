package com.fastpay.util;

import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

class PasswordUtilTest {

    @Test
    void bcryptHashMatchesOriginalPassword() {
        String hash = PasswordUtil.encode("correct horse battery staple");

        assertNotEquals("correct horse battery staple", hash);
        assertTrue(hash.startsWith("$2"));
        assertTrue(PasswordUtil.matches("correct horse battery staple", hash));
    }

    @Test
    void bcryptHashRejectsWrongPassword() {
        String hash = PasswordUtil.encode("right-password");

        assertFalse(PasswordUtil.matches("wrong-password", hash));
    }

    @Test
    void acceptsLegacyMd5HashForMigration() {
        String legacyHash = "5f4dcc3b5aa765d61d8327deb882cf99";

        assertTrue(PasswordUtil.isLegacyHash(legacyHash));
        assertTrue(PasswordUtil.matches("password", legacyHash));
        assertFalse(PasswordUtil.matches("wrong-password", legacyHash));
    }
}
