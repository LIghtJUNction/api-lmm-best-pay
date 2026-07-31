package com.fastpay.demo.config;

import org.springframework.beans.factory.InitializingBean;
import org.springframework.context.annotation.Profile;
import org.springframework.stereotype.Component;

import java.net.URI;
import java.util.Locale;

/**
 * Rejects incomplete or copied example configuration before the public demo starts.
 */
@Component
@Profile("prod")
public class ProductionConfigValidator implements InitializingBean {

    private final FastPayConfig config;

    public ProductionConfigValidator(FastPayConfig config) {
        this.config = config;
    }

    @Override
    public void afterPropertiesSet() {
        requireValue("FASTPAY_MERCHANT_NO", config.getMerchantNo());
        requireValue("FASTPAY_SHOP_NO", config.getShopNo());
        requireValue("FASTPAY_API_SECRET", config.getApiSecret());
        requireHttpUrl("FASTPAY_GATEWAY_URL", config.getGatewayUrl());
        requireHttpUrl("FASTPAY_DEMO_NOTIFY_URL", config.getNotifyUrl());
        requireHttpUrl("FASTPAY_DEMO_RETURN_URL", config.getReturnUrl());
    }

    static void requireValue(String name, String value) {
        if (value == null || value.isBlank() || looksLikePlaceholder(value)) {
            throw new IllegalStateException(name + " must be set to a non-placeholder value");
        }
    }

    static void requireHttpUrl(String name, String value) {
        requireValue(name, value);
        try {
            URI uri = URI.create(value);
            String scheme = uri.getScheme();
            if (uri.getHost() == null
                    || (!"http".equalsIgnoreCase(scheme) && !"https".equalsIgnoreCase(scheme))) {
                throw new IllegalArgumentException();
            }
        } catch (IllegalArgumentException exception) {
            throw new IllegalStateException(name + " must be an absolute HTTP(S) URL");
        }
    }

    private static boolean looksLikePlaceholder(String value) {
        String normalized = value.toLowerCase(Locale.ROOT);
        return normalized.contains("__")
                || normalized.contains("your_")
                || normalized.contains("placeholder")
                || normalized.contains("change-me")
                || normalized.contains("replace-");
    }
}
