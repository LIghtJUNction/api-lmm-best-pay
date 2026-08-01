//! Administrator and merchant APIs used by the two Vue back offices.

use axum::{
    Json, Router,
    extract::State,
    http::HeaderMap,
    routing::{get, post, put},
};
use chrono::{TimeZone, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::{
    AppState,
    auth::{AuthUser, generate_token, hash_password, is_legacy_md5, password_matches},
    error::AppError,
    money::Money,
    response::ApiResponse,
};

mod resources;

/// All authenticated administration and merchant routes.
pub fn backoffice_routes() -> Router<AppState> {
    Router::new()
        .route("/api/admin/login", post(admin_login))
        .route("/api/admin/dashboard", get(admin_dashboard))
        .route("/api/merchant/login", post(merchant_login))
        .route("/api/merchant/info", get(merchant_info))
        .route("/api/merchant/dashboard", get(merchant_dashboard))
        .route("/api/merchant/callback-config", put(update_callback_config))
        .route("/api/merchant/public-key", put(update_own_public_key))
        .route(
            "/api/merchant/notify/public-key",
            put(update_listener_public_key),
        )
        .route("/api/merchant/notify/config", get(notify_config))
        .merge(resources::routes())
}

/// Creates the configured administrator when the database has none.
///
/// # Errors
///
/// Returns an error if the initial password is absent or `SQLite` cannot persist it.
pub async fn initialize_default_admin(state: &AppState) -> Result<(), AppError> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM fp_admin WHERE deleted = 0")
        .fetch_one(&state.pool)
        .await?;
    if count != 0 {
        return Ok(());
    }
    if state.config.default_admin_password.is_empty() {
        return Err(AppError::Configuration(
            "数据库没有管理员，必须配置 FASTPAY_ADMIN_PASSWORD".into(),
        ));
    }
    let password = hash_password(&state.config.default_admin_password)?;
    sqlx::query(
        "INSERT INTO fp_admin (username, password, nickname, avatar, status) \
         VALUES (?, ?, '超级管理员', '/static/avatar/admin.png', 1)",
    )
    .bind(&state.config.default_admin_username)
    .bind(password)
    .execute(&state.pool)
    .await?;
    tracing::info!(username = %state.config.default_admin_username, "default administrator created");
    Ok(())
}

#[derive(Debug, Deserialize)]
struct LoginInput {
    username: String,
    password: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct LoginOutput {
    user_id: i64,
    username: String,
    nickname: Option<String>,
    avatar: Option<String>,
    user_type: String,
    token: String,
    merchant_no: Option<String>,
    api_key: Option<String>,
}

#[derive(Debug, FromRow)]
struct LoginAccount {
    id: i64,
    username: String,
    password: String,
    nickname: Option<String>,
    avatar: Option<String>,
    status: i64,
    merchant_no: Option<String>,
    api_key: Option<String>,
}

async fn admin_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<LoginInput>,
) -> Result<Json<ApiResponse<LoginOutput>>, AppError> {
    let account = sqlx::query_as::<_, LoginAccount>(
        "SELECT id, username, password, nickname, avatar, status, \
                NULL AS merchant_no, NULL AS api_key \
         FROM fp_admin WHERE username = ? AND deleted = 0",
    )
    .bind(input.username.trim())
    .fetch_optional(&state.pool)
    .await?;
    login(state, headers, input, account, "admin").await
}

async fn merchant_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<LoginInput>,
) -> Result<Json<ApiResponse<LoginOutput>>, AppError> {
    let account = sqlx::query_as::<_, LoginAccount>(
        "SELECT id, username, password, merchant_name AS nickname, \
                '/static/avatar/merchant.png' AS avatar, status, merchant_no, api_key \
         FROM fp_merchant WHERE username = ? AND deleted = 0",
    )
    .bind(input.username.trim())
    .fetch_optional(&state.pool)
    .await?;
    login(state, headers, input, account, "merchant").await
}

async fn login(
    state: AppState,
    headers: HeaderMap,
    input: LoginInput,
    account: Option<LoginAccount>,
    user_type: &str,
) -> Result<Json<ApiResponse<LoginOutput>>, AppError> {
    let account = account.ok_or_else(|| AppError::Business("用户名或密码错误".into()))?;
    if !password_matches(&input.password, &account.password) {
        return Err(AppError::Business("用户名或密码错误".into()));
    }
    match (user_type, account.status) {
        (_, 0) => return Err(AppError::Business("账号已被禁用".into())),
        ("merchant", 2) => {
            return Err(AppError::Business("账号待审核，请联系管理员".into()));
        }
        _ => {}
    }

    let now = Utc::now().timestamp();
    let ip = client_ip(&headers);
    let upgraded_password = if is_legacy_md5(&account.password) {
        Some(hash_password(&input.password)?)
    } else {
        None
    };
    let table = if user_type == "admin" {
        "fp_admin"
    } else {
        "fp_merchant"
    };
    let statement = format!(
        "UPDATE {table} SET password = COALESCE(?, password), last_login_time = ?, \
         last_login_ip = ?, update_time = ? WHERE id = ?"
    );
    sqlx::query(&statement)
        .bind(upgraded_password)
        .bind(now)
        .bind(ip)
        .bind(now)
        .bind(account.id)
        .execute(&state.pool)
        .await?;
    let token = generate_token(&state, account.id, &account.username, user_type)?;
    Ok(Json(ApiResponse::success(LoginOutput {
        user_id: account.id,
        username: account.username,
        nickname: account.nickname,
        avatar: account.avatar,
        user_type: user_type.to_owned(),
        token,
        merchant_no: account.merchant_no,
        api_key: account.api_key,
    })))
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Dashboard {
    today_order_count: i64,
    today_success_count: i64,
    today_amount: Money,
    total_order_count: i64,
    total_success_count: i64,
    total_amount: Money,
    merchant_count: i64,
    shop_count: i64,
    qrcode_count: i64,
    wxpay_count: i64,
    wxpay_amount: Money,
    alipay_count: i64,
    alipay_amount: Money,
    recent_stats: Vec<DailyStat>,
}

impl Default for Money {
    fn default() -> Self {
        Self::from_cents(0)
    }
}

#[derive(Debug, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
struct DailyStat {
    date: String,
    order_count: i64,
    success_count: i64,
    amount: Money,
}

#[derive(Debug, FromRow)]
struct DailyStatRow {
    date: String,
    order_count: i64,
    success_count: i64,
    amount_cents: i64,
}

async fn admin_dashboard(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<ApiResponse<Dashboard>>, AppError> {
    user.require_admin()?;
    Ok(Json(ApiResponse::success(
        dashboard(&state, None, true).await?,
    )))
}

async fn merchant_dashboard(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<ApiResponse<Dashboard>>, AppError> {
    let merchant_id = user.require_merchant()?;
    Ok(Json(ApiResponse::success(
        dashboard(&state, Some(merchant_id), false).await?,
    )))
}

async fn dashboard(
    state: &AppState,
    merchant_id: Option<i64>,
    include_admin_counts: bool,
) -> Result<Dashboard, AppError> {
    let start_of_day = Utc::now()
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .map(|value| value.and_utc().timestamp())
        .unwrap_or_default();
    let merchant_filter = merchant_id.map_or(String::new(), |_| " AND merchant_id = ?".into());
    let aggregate_sql = format!(
        "SELECT \
          COUNT(*) AS total_count, \
          SUM(CASE WHEN status = 1 THEN 1 ELSE 0 END) AS success_count, \
          COALESCE(SUM(CASE WHEN status = 1 THEN pay_amount_cents ELSE 0 END), 0) AS amount_cents, \
          SUM(CASE WHEN create_time >= ? THEN 1 ELSE 0 END) AS today_count, \
          SUM(CASE WHEN create_time >= ? AND status = 1 THEN 1 ELSE 0 END) AS today_success_count, \
          COALESCE(SUM(CASE WHEN create_time >= ? AND status = 1 THEN pay_amount_cents ELSE 0 END), 0) AS today_amount_cents, \
          SUM(CASE WHEN status = 1 AND pay_type = 'wxpay' THEN 1 ELSE 0 END) AS wxpay_count, \
          COALESCE(SUM(CASE WHEN status = 1 AND pay_type = 'wxpay' THEN pay_amount_cents ELSE 0 END), 0) AS wxpay_amount_cents, \
          SUM(CASE WHEN status = 1 AND pay_type = 'alipay' THEN 1 ELSE 0 END) AS alipay_count, \
          COALESCE(SUM(CASE WHEN status = 1 AND pay_type = 'alipay' THEN pay_amount_cents ELSE 0 END), 0) AS alipay_amount_cents \
         FROM fp_pay_order WHERE 1 = 1{merchant_filter}"
    );
    let mut query = sqlx::query_as::<_, Aggregate>(&aggregate_sql)
        .bind(start_of_day)
        .bind(start_of_day)
        .bind(start_of_day);
    if let Some(id) = merchant_id {
        query = query.bind(id);
    }
    let aggregate = query.fetch_one(&state.pool).await?;
    let merchant_count = if include_admin_counts {
        count(&state.pool, "fp_merchant", None).await?
    } else {
        0
    };
    let shop_count = count(&state.pool, "fp_shop", merchant_id).await?;
    let qrcode_count = count(&state.pool, "fp_pay_qrcode", merchant_id).await?;
    let recent_stats = recent_stats(state, merchant_id).await?;
    Ok(Dashboard {
        today_order_count: aggregate.today_count,
        today_success_count: aggregate.today_success_count,
        today_amount: Money::from_cents(aggregate.today_amount_cents),
        total_order_count: aggregate.total_count,
        total_success_count: aggregate.success_count,
        total_amount: Money::from_cents(aggregate.amount_cents),
        merchant_count,
        shop_count,
        qrcode_count,
        wxpay_count: aggregate.wxpay_count,
        wxpay_amount: Money::from_cents(aggregate.wxpay_amount_cents),
        alipay_count: aggregate.alipay_count,
        alipay_amount: Money::from_cents(aggregate.alipay_amount_cents),
        recent_stats,
    })
}

#[derive(Debug, FromRow)]
struct Aggregate {
    total_count: i64,
    success_count: i64,
    amount_cents: i64,
    today_count: i64,
    today_success_count: i64,
    today_amount_cents: i64,
    wxpay_count: i64,
    wxpay_amount_cents: i64,
    alipay_count: i64,
    alipay_amount_cents: i64,
}

async fn count(
    pool: &sqlx::SqlitePool,
    table: &str,
    merchant_id: Option<i64>,
) -> Result<i64, AppError> {
    let statement = if merchant_id.is_some() {
        format!("SELECT COUNT(*) FROM {table} WHERE deleted = 0 AND merchant_id = ?")
    } else {
        format!("SELECT COUNT(*) FROM {table} WHERE deleted = 0")
    };
    let mut query = sqlx::query_scalar(&statement);
    if let Some(id) = merchant_id {
        query = query.bind(id);
    }
    Ok(query.fetch_one(pool).await?)
}

async fn recent_stats(
    state: &AppState,
    merchant_id: Option<i64>,
) -> Result<Vec<DailyStat>, AppError> {
    let since = Utc::now().timestamp().saturating_sub(6 * 86_400);
    let filter = merchant_id.map_or(String::new(), |_| " AND merchant_id = ?".into());
    let statement = format!(
        "SELECT date(create_time, 'unixepoch') AS date, COUNT(*) AS order_count, \
          SUM(CASE WHEN status = 1 THEN 1 ELSE 0 END) AS success_count, \
          COALESCE(SUM(CASE WHEN status = 1 THEN pay_amount_cents ELSE 0 END), 0) AS amount_cents \
         FROM fp_pay_order WHERE create_time >= ?{filter} GROUP BY date ORDER BY date"
    );
    let mut query = sqlx::query_as::<_, DailyStatRow>(&statement).bind(since);
    if let Some(id) = merchant_id {
        query = query.bind(id);
    }
    Ok(query
        .fetch_all(&state.pool)
        .await?
        .into_iter()
        .map(|row| DailyStat {
            date: row.date,
            order_count: row.order_count,
            success_count: row.success_count,
            amount: Money::from_cents(row.amount_cents),
        })
        .collect())
}

async fn merchant_info(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<ApiResponse<resources::MerchantView>>, AppError> {
    let merchant_id = user.require_merchant()?;
    let merchant = resources::fetch_merchant(&state, merchant_id).await?;
    Ok(Json(ApiResponse::success(merchant)))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CallbackConfig {
    notify_url: Option<String>,
    return_url: Option<String>,
}

async fn update_callback_config(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<CallbackConfig>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    let merchant_id = user.require_merchant()?;
    sqlx::query(
        "UPDATE fp_merchant SET notify_url = ?, return_url = ?, update_time = ? \
         WHERE id = ? AND deleted = 0",
    )
    .bind(input.notify_url)
    .bind(input.return_url)
    .bind(Utc::now().timestamp())
    .bind(merchant_id)
    .execute(&state.pool)
    .await?;
    Ok(Json(ApiResponse::success(())))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PublicKeyInput {
    public_key: String,
}

async fn update_listener_public_key(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<PublicKeyInput>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    let merchant_id = user.require_merchant()?;
    let public_key = crate::sign::normalize_public_key(&input.public_key)
        .map_err(|error| AppError::Business(error.to_string()))?;
    sqlx::query(
        "UPDATE fp_merchant SET listener_public_key = ?, update_time = ? \
         WHERE id = ? AND deleted = 0",
    )
    .bind(public_key)
    .bind(Utc::now().timestamp())
    .bind(merchant_id)
    .execute(&state.pool)
    .await?;
    Ok(Json(ApiResponse::success(())))
}

async fn update_own_public_key(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<PublicKeyInput>,
) -> Result<Json<ApiResponse<resources::MerchantView>>, AppError> {
    let merchant_id = user.require_merchant()?;
    let merchant = resources::set_public_key(&state, merchant_id, &input.public_key).await?;
    Ok(Json(ApiResponse::success(merchant)))
}

async fn notify_config(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<ApiResponse<serde_json::Value>>, AppError> {
    let merchant_id = user.require_merchant()?;
    let listener_public_key: Option<String> = sqlx::query_scalar(
        "SELECT listener_public_key FROM fp_merchant WHERE id = ? AND deleted = 0",
    )
    .bind(merchant_id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::success(serde_json::json!({
        "callbackUrl": state.config.notify_callback_url,
        "listenerPublicKey": listener_public_key,
        "signatureAlgorithm": crate::sign::SIGNATURE_ALGORITHM
    }))))
}

fn client_ip(headers: &HeaderMap) -> String {
    ["x-forwarded-for", "proxy-client-ip", "wl-proxy-client-ip"]
        .into_iter()
        .find_map(|name| headers.get(name).and_then(|value| value.to_str().ok()))
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| !value.is_empty() && !value.eq_ignore_ascii_case("unknown"))
        .unwrap_or("unknown")
        .to_owned()
}

pub(super) fn format_time(timestamp: Option<i64>) -> Option<String> {
    timestamp
        .and_then(|value| Utc.timestamp_opt(value, 0).single())
        .map(|value| value.format("%Y-%m-%d %H:%M:%S").to_string())
}
