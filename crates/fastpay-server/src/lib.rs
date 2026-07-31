//! `FastPay`'s Rust HTTP service and `SQLite` persistence layer.

pub mod config;
pub mod db;
pub mod error;
pub mod hub;
pub mod merchant_notify;
pub mod money;
pub mod notify;
pub mod pay;
pub mod response;
pub mod sign;
pub mod websocket;

use axum::{Router, extract::State, routing::get};
use tower_http::{cors::CorsLayer, trace::TraceLayer};

use crate::{
    backoffice::backoffice_routes, config::Config, db::connect, error::AppError, hub::PaymentHub,
    merchant_notify::spawn_retry_worker, notify::notify_routes, pay::pay_routes,
    websocket::websocket_routes,
};

/// Shared application state used by request handlers.
#[derive(Clone)]
pub struct AppState {
    /// `SQLite` connection pool.
    pub pool: sqlx::SqlitePool,
    /// Runtime configuration.
    pub config: Config,
    /// In-process payment event broadcaster.
    pub hub: PaymentHub,
}

/// Opens the database, applies migrations, and builds the HTTP router.
///
/// # Errors
///
/// Returns an error when `SQLite` cannot be opened or migrated.
pub async fn build_app(config: Config) -> Result<Router, AppError> {
    let pool = connect(&config.database_url).await?;
    build_app_with_pool(config, pool).await
}

/// Builds the HTTP router with an already-open `SQLite` pool.
///
/// # Errors
///
/// Returns an error when embedded migrations cannot be applied.
pub async fn build_app_with_pool(
    config: Config,
    pool: sqlx::SqlitePool,
) -> Result<Router, AppError> {
    sqlx::migrate!("./migrations").run(&pool).await?;
    let state = AppState {
        pool,
        config,
        hub: PaymentHub::default(),
    };
    backoffice::initialize_default_admin(&state).await?;
    spawn_retry_worker(state.clone());
    let service_routes = Router::new()
        .route("/", get(index))
        .route("/api", get(index))
        .route("/api/", get(index))
        .route("/api/health", get(health))
        .route("/api/info", get(info))
        .merge(pay_routes())
        .merge(notify_routes())
        .merge(websocket_routes());
    let service_routes = service_routes.merge(backoffice_routes());

    Ok(Router::new()
        .route("/fastpay-server/", get(index))
        .merge(service_routes.clone())
        .nest("/fastpay-server", service_routes)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state))
}

async fn index() -> axum::Json<serde_json::Value> {
    axum::Json(serde_json::json!({
        "name": "FastPay",
        "runtime": "rust",
        "database": "sqlite"
    }))
}

async fn health() -> axum::Json<serde_json::Value> {
    axum::Json(serde_json::json!({"status": "UP"}))
}

async fn info(
    State(state): State<AppState>,
) -> axum::Json<crate::response::ApiResponse<serde_json::Value>> {
    axum::Json(crate::response::ApiResponse::success(serde_json::json!({
        "name": "Fast 易支付",
        "description": "个人免签支付平台 API",
        "version": env!("CARGO_PKG_VERSION"),
        "runtime": "rust",
        "database": "sqlite",
        "signatureAlgorithm": "Ed25519",
        "platformPublicKey": state.config.platform_public_key,
        "endpoints": {
            "管理后台登录": "POST /api/admin/login",
            "管理后台控制台": "GET /api/admin/dashboard",
            "商户登录": "POST /api/merchant/login",
            "商户控制台": "GET /api/merchant/dashboard",
            "创建支付订单": "POST /api/pay/create",
            "查询订单": "GET /api/pay/query"
        }
    })))
}
pub mod auth;
pub mod backoffice;
