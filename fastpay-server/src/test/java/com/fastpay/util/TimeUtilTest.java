package com.fastpay.util;

import org.junit.jupiter.api.Test;

import java.time.LocalDateTime;
import java.time.ZoneId;

import static org.assertj.core.api.Assertions.assertThat;

class TimeUtilTest {

    @Test
    void convertsServerLocalTimeToEpochSeconds() {
        long result = TimeUtil.toEpochSecond(
                LocalDateTime.of(2026, 7, 31, 19, 30),
                ZoneId.of("Asia/Shanghai"));

        assertThat(result).isEqualTo(1785497400L);
    }
}
