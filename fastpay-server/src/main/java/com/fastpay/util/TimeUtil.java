package com.fastpay.util;

import java.time.LocalDateTime;
import java.time.ZoneId;
import java.util.Objects;

/**
 * Time conversion helpers for public API responses.
 */
public final class TimeUtil {

    private TimeUtil() {
    }

    /**
     * Converts a server-local date-time to a Unix timestamp in seconds.
     */
    public static long toEpochSecond(LocalDateTime value) {
        return toEpochSecond(value, ZoneId.systemDefault());
    }

    static long toEpochSecond(LocalDateTime value, ZoneId zoneId) {
        Objects.requireNonNull(value, "value");
        Objects.requireNonNull(zoneId, "zoneId");
        return value.atZone(zoneId).toEpochSecond();
    }
}
