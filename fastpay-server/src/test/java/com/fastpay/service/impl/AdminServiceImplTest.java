package com.fastpay.service.impl;

import cn.hutool.crypto.SecureUtil;
import com.fastpay.common.BusinessException;
import com.fastpay.common.Constants;
import com.fastpay.dto.LoginDTO;
import com.fastpay.entity.Admin;
import com.fastpay.mapper.AdminMapper;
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

class AdminServiceImplTest {

    @Test
    void successfulLegacyLoginPersistsBcryptReplacement() {
        String rawPassword = "legacy-admin-password";
        Admin admin = adminWithLegacyPassword(rawPassword);
        AdminServiceImpl service = service();
        doReturn(admin).when(service).getOne(any());
        doReturn(true).when(service).updateById(any(Admin.class));

        service.login(login("admin", rawPassword), "127.0.0.1");

        ArgumentCaptor<Admin> captor = ArgumentCaptor.forClass(Admin.class);
        verify(service).updateById(captor.capture());
        String replacement = captor.getValue().getPassword();
        assertFalse(PasswordUtil.isLegacyHash(replacement));
        org.junit.jupiter.api.Assertions.assertTrue(PasswordUtil.matches(rawPassword, replacement));
    }

    @Test
    void failedLegacyLoginDoesNotMigrateHash() {
        AdminServiceImpl service = service();
        doReturn(adminWithLegacyPassword("correct-password")).when(service).getOne(any());

        assertThrows(BusinessException.class,
                () -> service.login(login("admin", "wrong-password"), "127.0.0.1"));

        verify(service, never()).updateById(any(Admin.class));
    }

    private AdminServiceImpl service() {
        JwtUtil jwtUtil = mock(JwtUtil.class);
        when(jwtUtil.generateToken(any(), any(), any())).thenReturn("token");
        return spy(new AdminServiceImpl(
                jwtUtil,
                mock(MerchantMapper.class),
                mock(ShopMapper.class),
                mock(PayQrcodeMapper.class),
                mock(PayOrderMapper.class)));
    }

    private Admin adminWithLegacyPassword(String rawPassword) {
        Admin admin = new Admin();
        admin.setId(1L);
        admin.setUsername("admin");
        admin.setPassword(SecureUtil.md5(rawPassword));
        admin.setStatus(Constants.Status.ENABLED);
        return admin;
    }

    private LoginDTO login(String username, String password) {
        LoginDTO dto = new LoginDTO();
        dto.setUsername(username);
        dto.setPassword(password);
        return dto;
    }
}
