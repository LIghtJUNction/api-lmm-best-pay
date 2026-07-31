package com.fastpay.demo.config;

import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertDoesNotThrow;
import static org.junit.jupiter.api.Assertions.assertThrows;

class ProductionConfigValidatorTest {

    @Test
    void acceptsCompleteProductionConfiguration() {
        assertDoesNotThrow(validConfigValidator()::afterPropertiesSet);
    }

    @Test
    void rejectsBlankValue() {
        FastPayConfig config = validConfig();
        config.setMerchantNo(" ");

        assertThrows(IllegalStateException.class,
                () -> new ProductionConfigValidator(config).afterPropertiesSet());
    }

    @Test
    void rejectsCopiedPlaceholder() {
        FastPayConfig config = validConfig();
        config.setApiSecret("dev-only-placeholder");

        assertThrows(IllegalStateException.class,
                () -> new ProductionConfigValidator(config).afterPropertiesSet());
    }

    @Test
    void rejectsInvalidUrl() {
        FastPayConfig config = validConfig();
        config.setGatewayUrl("/fastpay-server");

        assertThrows(IllegalStateException.class,
                () -> new ProductionConfigValidator(config).afterPropertiesSet());
    }

    private ProductionConfigValidator validConfigValidator() {
        return new ProductionConfigValidator(validConfig());
    }

    private FastPayConfig validConfig() {
        FastPayConfig config = new FastPayConfig();
        config.setMerchantNo("merchant-production");
        config.setShopNo("shop-production");
        config.setApiSecret("strong-api-secret");
        config.setGatewayUrl("https://pay.example.test/fastpay-server");
        config.setNotifyUrl("https://pay.example.test/demo/pay/notify");
        config.setReturnUrl("https://pay.example.test/demo/pay/return");
        return config;
    }
}
