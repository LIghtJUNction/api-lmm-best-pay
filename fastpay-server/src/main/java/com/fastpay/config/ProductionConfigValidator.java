package com.fastpay.config;

import org.springframework.beans.factory.InitializingBean;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.context.annotation.Profile;
import org.springframework.stereotype.Component;

import java.net.URI;
import java.util.Locale;

/**
 * Rejects incomplete or copied example configuration before production starts.
 */
@Component
@Profile("prod")
public class ProductionConfigValidator implements InitializingBean {

    private final String dbUsername;
    private final String dbPassword;
    private final String jwtSecret;
    private final String adminUsername;
    private final String adminPassword;
    private final String pageDomain;
    private final String callbackUrl;

    public ProductionConfigValidator(
            @Value("${spring.datasource.username}") String dbUsername,
            @Value("${spring.datasource.password}") String dbPassword,
            @Value("${fastpay.jwt.secret}") String jwtSecret,
            @Value("${fastpay.admin.username}") String adminUsername,
            @Value("${fastpay.admin.password}") String adminPassword,
            @Value("${fastpay.pay.page-domain}") String pageDomain,
            @Value("${fastpay.notify.callback-url}") String callbackUrl) {
        this.dbUsername = dbUsername;
        this.dbPassword = dbPassword;
        this.jwtSecret = jwtSecret;
        this.adminUsername = adminUsername;
        this.adminPassword = adminPassword;
        this.pageDomain = pageDomain;
        this.callbackUrl = callbackUrl;
    }

    @Override
    public void afterPropertiesSet() {
        requireValue("FASTPAY_DB_USERNAME", dbUsername);
        requireValue("FASTPAY_DB_PASSWORD", dbPassword);
        requireValue("FASTPAY_ADMIN_USERNAME", adminUsername);
        requireValue("FASTPAY_ADMIN_PASSWORD", adminPassword);
        requireValue("FASTPAY_JWT_SECRET", jwtSecret);
        if (jwtSecret.length() < 32) {
            throw new IllegalStateException("FASTPAY_JWT_SECRET must contain at least 32 characters");
        }
        requireHttpUrl("FASTPAY_PAGE_DOMAIN", pageDomain);
        requireHttpUrl("FASTPAY_CALLBACK_URL", callbackUrl);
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
