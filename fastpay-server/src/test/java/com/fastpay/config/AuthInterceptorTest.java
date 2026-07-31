package com.fastpay.config;

import com.fastpay.common.BusinessException;
import com.fastpay.common.Constants;
import com.fastpay.util.JwtUtil;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.mockito.Mockito.mock;
import static org.mockito.Mockito.when;

class AuthInterceptorTest {

    private static final String TOKEN = "valid-token";

    private JwtUtil jwtUtil;
    private AuthInterceptor interceptor;
    private HttpServletResponse response;

    @BeforeEach
    void setUp() {
        jwtUtil = mock(JwtUtil.class);
        interceptor = new AuthInterceptor(jwtUtil);
        response = mock(HttpServletResponse.class);

        when(jwtUtil.validateToken(TOKEN)).thenReturn(true);
        when(jwtUtil.getUserId(TOKEN)).thenReturn(1L);
        when(jwtUtil.getUsername(TOKEN)).thenReturn("tester");
    }

    @Test
    void adminCannotAccessMerchantRouteWithContextPath() {
        HttpServletRequest request = authenticatedRequest(
                "GET", "/fastpay-server/api/merchant/orders", "/api/merchant/orders", "admin");

        BusinessException error = assertThrows(
                BusinessException.class, () -> interceptor.preHandle(request, response, new Object()));

        assertEquals(403, error.getCode());
    }

    @Test
    void merchantCannotAccessAdminRouteWithContextPath() {
        HttpServletRequest request = authenticatedRequest(
                "GET", "/fastpay-server/api/admin/orders", "/api/admin/orders", "merchant");

        BusinessException error = assertThrows(
                BusinessException.class, () -> interceptor.preHandle(request, response, new Object()));

        assertEquals(403, error.getCode());
    }

    @Test
    void adminCanAccessAdminRoute() {
        HttpServletRequest request = authenticatedRequest(
                "GET", "/fastpay-server/api/admin/orders", "/api/admin/orders", "admin");

        assertTrue(interceptor.preHandle(request, response, new Object()));
    }

    @Test
    void merchantCanAccessMerchantRoute() {
        HttpServletRequest request = authenticatedRequest(
                "GET", "/fastpay-server/api/merchant/orders", "/api/merchant/orders", "merchant");

        assertTrue(interceptor.preHandle(request, response, new Object()));
    }

    @Test
    void optionsRequestPassesWithoutToken() {
        HttpServletRequest request = mock(HttpServletRequest.class);
        when(request.getMethod()).thenReturn("OPTIONS");

        assertTrue(interceptor.preHandle(request, response, new Object()));
    }

    private HttpServletRequest authenticatedRequest(
            String method, String requestUri, String servletPath, String userType) {
        HttpServletRequest request = mock(HttpServletRequest.class);
        when(request.getMethod()).thenReturn(method);
        when(request.getRequestURI()).thenReturn(requestUri);
        when(request.getServletPath()).thenReturn(servletPath);
        when(request.getHeader(Constants.Header.AUTHORIZATION))
                .thenReturn(Constants.Header.BEARER + TOKEN);
        when(jwtUtil.getUserType(TOKEN)).thenReturn(userType);
        return request;
    }
}
