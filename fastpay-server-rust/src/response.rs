//! Legacy-compatible API envelopes.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

/// Response body retained for compatibility with the Vue applications.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiResponse<T> {
    /// Application-level result code.
    pub code: u16,
    /// Human-readable result message.
    pub message: String,
    /// Optional response payload.
    pub data: Option<T>,
    /// Unix timestamp in milliseconds.
    pub timestamp: u128,
}

impl<T> ApiResponse<T> {
    /// Creates a successful response.
    pub fn success(data: T) -> Self {
        Self {
            code: 200,
            message: "操作成功".into(),
            data: Some(data),
            timestamp: now_millis(),
        }
    }

    /// Creates a business-error response matching the legacy service.
    pub fn error(message: impl Into<String>) -> Self {
        Self::failure(500, message)
    }

    /// Creates a failure response with a legacy-compatible application code.
    pub fn failure(code: u16, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
            timestamp: now_millis(),
        }
    }
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis())
}
