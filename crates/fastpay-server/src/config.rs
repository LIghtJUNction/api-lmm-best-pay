//! Environment-backed runtime configuration.

use std::env;

use crate::{
    error::AppError,
    sign::{generate_key_pair, public_key_from_private},
};

/// Runtime settings for the `FastPay` service.
#[derive(Clone)]
pub struct Config {
    /// Socket address accepted by `TcpListener`.
    pub server_address: String,
    /// `SQLx` `SQLite` connection URL.
    pub database_url: String,
    /// Public merchant frontend origin.
    pub page_domain: String,
    /// Lifetime of a newly-created payment order.
    pub order_timeout_minutes: i64,
    /// HMAC secret used to sign back-office JWTs.
    pub jwt_secret: String,
    /// Back-office JWT lifetime.
    pub jwt_expire_hours: i64,
    /// Username used only when the administrator table is empty.
    pub default_admin_username: String,
    /// Password used only when the administrator table is empty.
    pub default_admin_password: String,
    /// Public listener callback URL shown to merchants.
    pub notify_callback_url: String,
    /// Base64 Ed25519 private key used to sign platform-to-merchant callbacks.
    pub platform_private_key: String,
    /// Base64 Ed25519 public key published to merchants for callback verification.
    pub platform_public_key: String,
}

impl Config {
    /// Reads configuration from environment variables.
    ///
    /// # Errors
    ///
    /// Returns an error when the timeout is invalid or shorter than ten minutes.
    pub fn from_env() -> Result<Self, AppError> {
        let timeout = env::var("FASTPAY_ORDER_TIMEOUT_MINUTES")
            .unwrap_or_else(|_| "10".to_owned())
            .parse::<i64>()
            .map_err(|_| {
                AppError::Configuration("FASTPAY_ORDER_TIMEOUT_MINUTES 必须是整数".into())
            })?;

        let page_domain =
            env::var("FASTPAY_PAGE_DOMAIN").unwrap_or_else(|_| "http://localhost:5174".into());
        let mut config = Self::new(
            env::var("FASTPAY_SERVER_ADDRESS").unwrap_or_else(|_| "127.0.0.1:7002".into()),
            env::var("FASTPAY_DATABASE_URL")
                .unwrap_or_else(|_| "sqlite://./data/fastpay.db".into()),
            &page_domain,
            timeout,
        )?;
        config.jwt_secret = env::var("FASTPAY_JWT_SECRET")
            .map_err(|_| AppError::Configuration("FASTPAY_JWT_SECRET 未配置".into()))?;
        if config.jwt_secret.len() < 32 {
            return Err(AppError::Configuration(
                "FASTPAY_JWT_SECRET 至少需要 32 字节".into(),
            ));
        }
        config.jwt_expire_hours = env::var("FASTPAY_JWT_EXPIRE_HOURS")
            .unwrap_or_else(|_| "24".into())
            .parse::<i64>()
            .map_err(|_| AppError::Configuration("FASTPAY_JWT_EXPIRE_HOURS 必须是整数".into()))?;
        if config.jwt_expire_hours <= 0 {
            return Err(AppError::Configuration(
                "FASTPAY_JWT_EXPIRE_HOURS 必须大于 0".into(),
            ));
        }
        config.default_admin_username =
            env::var("FASTPAY_ADMIN_USERNAME").unwrap_or_else(|_| "admin".into());
        config.default_admin_password = env::var("FASTPAY_ADMIN_PASSWORD").unwrap_or_default();
        config.notify_callback_url = env::var("FASTPAY_NOTIFY_CALLBACK_URL").unwrap_or_default();
        config.platform_private_key = env::var("FASTPAY_PLATFORM_PRIVATE_KEY")
            .map_err(|_| AppError::Configuration("FASTPAY_PLATFORM_PRIVATE_KEY 未配置".into()))?;
        config.platform_public_key = public_key_from_private(&config.platform_private_key)
            .map_err(|error| AppError::Configuration(error.to_string()))?;
        Ok(config)
    }

    /// Constructs validated configuration.
    ///
    /// # Errors
    ///
    /// Returns an error when the timeout is shorter than ten minutes.
    pub fn new(
        server_address: String,
        database_url: String,
        page_domain: &str,
        order_timeout_minutes: i64,
    ) -> Result<Self, AppError> {
        if order_timeout_minutes < 10 {
            return Err(AppError::Configuration(
                "FASTPAY_ORDER_TIMEOUT_MINUTES 不能少于 10 分钟".into(),
            ));
        }

        let platform_keys = generate_key_pair();
        Ok(Self {
            server_address,
            database_url,
            page_domain: page_domain.trim_end_matches('/').to_owned(),
            order_timeout_minutes,
            jwt_secret: "fastpay-integration-test-secret-32-bytes".into(),
            jwt_expire_hours: 24,
            default_admin_username: "admin".into(),
            default_admin_password: "test-password".into(),
            notify_callback_url: String::new(),
            platform_private_key: platform_keys.private_key,
            platform_public_key: platform_keys.public_key,
        })
    }
}
