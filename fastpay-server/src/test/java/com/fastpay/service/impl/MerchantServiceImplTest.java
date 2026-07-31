package com.fastpay.service.impl;

import cn.hutool.crypto.SecureUtil;
import com.fastpay.common.BusinessException;
import com.fastpay.common.Constants;
import com.fastpay.dto.LoginDTO;
import com.fastpay.entity.Merchant;
import com.fastpay.mapper.MerchantMapper;
import com.fastpay.mapper.PayOrderMapper;
import com.fastpay.mapper.PayQrcodeMapper;
import com.fastpay.mapper.ShopMapper;
import com.fastpay.util.JwtUtil;
import com.fastpay.util.PasswordUtil;
import org.junit.jupiter.api.Test;
import org.mockito.ArgumentCaptor;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.Mockito.doReturn;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.never;
import static org.mockito.Mockito.spy;
import static org.mockito.Mockito.verify;
import static org.mockito.Mockito.when;

class MerchantServiceImplTest {

    @Test
    void successfulLegacyLoginPersistsBcryptReplacement() {
        String rawPassword = "legacy-merchant-password";
        Merchant merchant = merchantWithLegacyPassword(rawPassword);
        MerchantServiceImpl service = service();
        doReturn(merchant).when(service).getOne(any());
        doReturn(true).when(service).updateById(any(Merchant.class));

        service.login(login("merchant", rawPassword), "127.0.0.1");

        ArgumentCaptor<Merchant> captor = ArgumentCaptor.forClass(Merchant.class);
        verify(service).updateById(captor.capture());
        String replacement = captor.getValue().getPassword();
        assertFalse(PasswordUtil.isLegacyHash(replacement));
        org.junit.jupiter.api.Assertions.assertTrue(PasswordUtil.matches(rawPassword, replacement));
    }

    @Test
    void failedLegacyLoginDoesNotMigrateHash() {
        MerchantServiceImpl service = service();
        doReturn(merchantWithLegacyPassword("correct-password")).when(service).getOne(any());

        assertThrows(BusinessException.class,
                () -> service.login(login("merchant", "wrong-password"), "127.0.0.1"));

        verify(service, never()).updateById(any(Merchant.class));
    }

    private MerchantServiceImpl service() {
        JwtUtil jwtUtil = mock(JwtUtil.class);
        when(jwtUtil.generateToken(any(), any(), any())).thenReturn("token");
        return spy(new MerchantServiceImpl(
                jwtUtil,
                mock(ShopMapper.class),
                mock(PayQrcodeMapper.class),
                mock(PayOrderMapper.class)));
    }

    private Merchant merchantWithLegacyPassword(String rawPassword) {
        Merchant merchant = new Merchant();
        merchant.setId(2L);
        merchant.setUsername("merchant");
        merchant.setMerchantNo("merchant-no");
        merchant.setPassword(SecureUtil.md5(rawPassword));
        merchant.setStatus(Constants.Status.ENABLED);
        return merchant;
    }

    private LoginDTO login(String username, String password) {
        LoginDTO dto = new LoginDTO();
        dto.setUsername(username);
        dto.setPassword(password);
        return dto;
    }
}
