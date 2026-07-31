package com.fastpay.config;

import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertDoesNotThrow;
import static org.junit.jupiter.api.Assertions.assertThrows;

class ProductionConfigValidatorTest {

    @Test
    void acceptsCompleteProductionConfiguration() {
        ProductionConfigValidator validator = validator(
                "database-user", "strong-db-password", "0123456789abcdef0123456789abcdef",
                "administrator", "strong-admin-password",
                "https://pay.example.test/fastpay-merchant",
                "https://pay.example.test/fastpay-server/api/notify/callback");

        assertDoesNotThrow(validator::afterPropertiesSet);
    }

    @Test
    void rejectsBlankValue() {
        assertThrows(IllegalStateException.class, () -> validator(
                "", "strong-db-password", "0123456789abcdef0123456789abcdef",
                "administrator", "strong-admin-password",
                "https://pay.example.test/fastpay-merchant",
                "https://pay.example.test/callback").afterPropertiesSet());
    }

    @Test
    void rejectsShortJwtSecret() {
        assertThrows(IllegalStateException.class, () -> validator(
                "database-user", "strong-db-password", "too-short",
                "administrator", "strong-admin-password",
                "https://pay.example.test/fastpay-merchant",
                "https://pay.example.test/callback").afterPropertiesSet());
    }

    @Test
    void rejectsCopiedPlaceholder() {
        assertThrows(IllegalStateException.class, () -> validator(
                "database-user", "__DB_PASSWORD__", "0123456789abcdef0123456789abcdef",
                "administrator", "strong-admin-password",
                "https://pay.example.test/fastpay-merchant",
                "https://pay.example.test/callback").afterPropertiesSet());
    }

    @Test
    void rejectsInvalidUrl() {
        assertThrows(IllegalStateException.class, () -> validator(
                "database-user", "strong-db-password", "0123456789abcdef0123456789abcdef",
                "administrator", "strong-admin-password", "file:///tmp/page",
                "https://pay.example.test/callback").afterPropertiesSet());
    }

    private ProductionConfigValidator validator(
            String dbUsername, String dbPassword, String jwtSecret,
            String adminUsername, String adminPassword, String pageDomain, String callbackUrl) {
        return new ProductionConfigValidator(
                dbUsername, dbPassword, jwtSecret, adminUsername, adminPassword, pageDomain, callbackUrl);
    }
}
