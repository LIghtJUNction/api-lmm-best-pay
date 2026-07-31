//! Environment-backed runtime configuration.

use std::env;

use crate::error::AppError;

/// Runtime settings for the `FastPay` service.
#[derive(Clone, Debug)]
pub struct Config {
    /// Socket address accepted by `TcpListener`.
    pub server_address: String,
    /// `SQLx` `SQLite` connection URL.
    pub database_url: String,
    /// Public merchant frontend origin.
    pub page_domain: String,
    /// Lifetime of a newly-created payment order.
    pub order_timeout_minutes: i64,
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
        Self::new(
            env::var("FASTPAY_SERVER_ADDRESS").unwrap_or_else(|_| "127.0.0.1:7002".into()),
            env::var("FASTPAY_DATABASE_URL")
                .unwrap_or_else(|_| "sqlite://./data/fastpay.db".into()),
            &page_domain,
            timeout,
        )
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

        Ok(Self {
            server_address,
            database_url,
            page_domain: page_domain.trim_end_matches('/').to_owned(),
            order_timeout_minutes,
        })
    }
}
