package com.fastpay.entity;

import com.fasterxml.jackson.databind.ObjectMapper;
import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;

class MerchantSerializationTest {

    private final ObjectMapper objectMapper = new ObjectMapper();

    @Test
    void passwordIsAcceptedOnInputButNeverSerialized() throws Exception {
        Merchant merchant = objectMapper.readValue(
                "{\"username\":\"merchant\",\"password\":\"plain-input\"}", Merchant.class);

        assertEquals("plain-input", merchant.getPassword());
        assertFalse(objectMapper.writeValueAsString(merchant).contains("password"));
    }
}
