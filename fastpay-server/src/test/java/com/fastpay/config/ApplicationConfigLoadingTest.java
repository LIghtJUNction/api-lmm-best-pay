package com.fastpay.config;

import org.junit.jupiter.api.Test;
import org.springframework.boot.test.context.ConfigDataApplicationContextInitializer;
import org.springframework.boot.test.context.runner.ApplicationContextRunner;

import static org.assertj.core.api.Assertions.assertThat;

class ApplicationConfigLoadingTest {

    private final ApplicationContextRunner contextRunner = new ApplicationContextRunner()
            .withInitializer(new ConfigDataApplicationContextInitializer());

    @Test
    void standardApplicationConfigActivatesDevByDefault() {
        contextRunner.run(context -> {
            assertThat(context).hasNotFailed();
            assertThat(context.getEnvironment().getActiveProfiles()).containsExactly("dev");
            assertThat(context.getEnvironment().getProperty("spring.application.name"))
                    .isEqualTo("fastpay-server");
            assertThat(context.getEnvironment().getProperty("server.port")).isEqualTo("7001");
            assertThat(context.getEnvironment().getProperty("fastpay.pay.order-timeout-minutes"))
                    .isEqualTo("10");
        });
    }
}
