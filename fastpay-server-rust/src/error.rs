//! HTTP-safe error mapping.

use axum::{Json, response::IntoResponse};
use thiserror::Error;

use crate::response::ApiResponse;

/// Errors returned by configuration, persistence, and business rules.
#[derive(Debug, Error)]
pub enum AppError {
    /// Invalid runtime configuration.
    #[error("{0}")]
    Configuration(String),
    /// A request violates a business rule.
    #[error("{0}")]
    Business(String),
    /// Authentication is absent or expired.
    #[error("{0}")]
    Unauthorized(String),
    /// Authentication is valid but has the wrong role.
    #[error("{0}")]
    Forbidden(String),
    /// An internal `SQLite` operation failed.
    #[error("database operation failed")]
    Database(#[from] sqlx::Error),
    /// An embedded migration failed.
    #[error("database migration failed")]
    Migration(#[from] sqlx::migrate::MigrateError),
}

impl IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        match self {
            Self::Business(message) | Self::Configuration(message) => {
                Json(ApiResponse::<()>::error(message)).into_response()
            }
            Self::Unauthorized(message) => {
                Json(ApiResponse::<()>::failure(401, message)).into_response()
            }
            Self::Forbidden(message) => {
                Json(ApiResponse::<()>::failure(403, message)).into_response()
            }
            Self::Database(error) => {
                tracing::error!(%error, "SQLite request failed");
                Json(ApiResponse::<()>::error("服务器内部错误")).into_response()
            }
            Self::Migration(error) => {
                tracing::error!(%error, "SQLite migration failed");
                Json(ApiResponse::<()>::error("数据库迁移失败")).into_response()
            }
        }
    }
}
