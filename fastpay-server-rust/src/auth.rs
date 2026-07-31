//! Back-office authentication, password migration, and route extractors.

use axum::{extract::FromRequestParts, http::request::Parts};
use bcrypt::{DEFAULT_COST, hash, verify};
use chrono::Utc;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};

use crate::{AppState, error::AppError};

/// Validated identity attached to an authenticated request.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthUser {
    /// Database identifier of the administrator or merchant.
    pub user_id: i64,
    /// Login username.
    pub username: String,
    /// Either `admin` or `merchant`.
    pub user_type: String,
    exp: i64,
    iat: i64,
    sub: String,
}

impl AuthUser {
    /// Rejects an authenticated identity that is not an administrator.
    ///
    /// # Errors
    ///
    /// Returns a forbidden error for non-administrator identities.
    pub fn require_admin(&self) -> Result<(), AppError> {
        if self.user_type == "admin" {
            Ok(())
        } else {
            Err(AppError::Forbidden("无权访问管理后台".into()))
        }
    }

    /// Returns the merchant ID or rejects a non-merchant identity.
    ///
    /// # Errors
    ///
    /// Returns a forbidden error for non-merchant identities.
    pub fn require_merchant(&self) -> Result<i64, AppError> {
        if self.user_type == "merchant" {
            Ok(self.user_id)
        } else {
            Err(AppError::Forbidden("无权访问商户平台".into()))
        }
    }
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| AppError::Unauthorized("请先登录".into()))?;
        let token = header
            .strip_prefix("Bearer ")
            .filter(|value| !value.is_empty())
            .ok_or_else(|| AppError::Unauthorized("请先登录".into()))?;
        decode_token(token, &state.config.jwt_secret)
            .map_err(|_| AppError::Unauthorized("登录已过期，请重新登录".into()))
    }
}

/// Generates an HS256 token compatible with the former Java claims.
///
/// # Errors
///
/// Returns an error when token encoding fails.
pub fn generate_token(
    state: &AppState,
    user_id: i64,
    username: &str,
    user_type: &str,
) -> Result<String, AppError> {
    let now = Utc::now().timestamp();
    let claims = AuthUser {
        user_id,
        username: username.to_owned(),
        user_type: user_type.to_owned(),
        exp: now.saturating_add(state.config.jwt_expire_hours.saturating_mul(3600)),
        iat: now,
        sub: username.to_owned(),
    };
    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(state.config.jwt_secret.as_bytes()),
    )
    .map_err(|error| {
        tracing::error!(%error, "JWT generation failed");
        AppError::Business("登录失败".into())
    })
}

fn decode_token(token: &str, secret: &str) -> Result<AuthUser, jsonwebtoken::errors::Error> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_required_spec_claims(&["exp", "iat", "sub"]);
    decode::<AuthUser>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .map(|data| data.claims)
}

/// Verifies `BCrypt` hashes and the legacy 32-character MD5 format.
#[must_use]
pub fn password_matches(raw: &str, stored: &str) -> bool {
    if is_legacy_md5(stored) {
        format!("{:x}", md5::compute(raw.as_bytes())).eq_ignore_ascii_case(stored)
    } else {
        verify(raw, stored).unwrap_or(false)
    }
}

/// Creates a `BCrypt` password hash.
///
/// # Errors
///
/// Returns an error when password hashing fails.
pub fn hash_password(raw: &str) -> Result<String, AppError> {
    hash(raw, DEFAULT_COST).map_err(|error| {
        tracing::error!(%error, "password hashing failed");
        AppError::Business("密码处理失败".into())
    })
}

/// Returns whether a stored password is the legacy MD5 representation.
#[must_use]
pub fn is_legacy_md5(stored: &str) -> bool {
    stored.len() == 32 && stored.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::{hash_password, is_legacy_md5, password_matches};

    #[test]
    fn password_matches_should_accept_legacy_md5() {
        assert!(password_matches(
            "secret",
            "5ebe2294ecd0e0f08eab7690d2a6ee69"
        ));
    }

    #[test]
    fn password_matches_should_accept_bcrypt() {
        let hash = hash_password("secret")
            .unwrap_or_else(|error| panic!("password should hash in test: {error}"));

        assert!(password_matches("secret", &hash));
    }

    #[test]
    fn is_legacy_md5_should_reject_bcrypt() {
        assert!(!is_legacy_md5("$2b$12$not-an-md5-hash"));
    }
}
