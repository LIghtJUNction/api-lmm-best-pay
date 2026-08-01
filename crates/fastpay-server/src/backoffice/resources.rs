use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post, put},
};
use chrono::Utc;
use rand::{Rng, distr::Alphanumeric};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::{
    AppState,
    auth::{AuthUser, hash_password},
    error::AppError,
    merchant_notify::spawn_delivery,
    money::Money,
    response::ApiResponse,
    sign::{SIGNATURE_ALGORITHM, normalize_public_key},
};

use super::format_time;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/admin/merchant/page", get(admin_merchant_page))
        .route("/api/admin/merchant/list", get(admin_merchant_list))
        .route("/api/admin/merchant", post(admin_create_merchant))
        .route(
            "/api/admin/merchant/{id}",
            get(admin_merchant_detail).put(admin_update_merchant),
        )
        .route(
            "/api/admin/merchant/{id}/status",
            put(admin_merchant_status),
        )
        .route("/api/admin/shop/page", get(admin_shop_page))
        .route("/api/admin/shop/list", get(admin_shop_list))
        .route("/api/admin/shop", post(admin_create_shop))
        .route(
            "/api/admin/shop/{id}",
            get(admin_shop_detail)
                .put(admin_update_shop)
                .delete(admin_delete_shop),
        )
        .route("/api/admin/shop/{id}/status", put(admin_shop_status))
        .route("/api/merchant/shop/page", get(merchant_shop_page))
        .route("/api/merchant/shop/list", get(merchant_shop_list))
        .route("/api/merchant/shop", post(merchant_create_shop))
        .route(
            "/api/merchant/shop/{id}",
            get(merchant_shop_detail)
                .put(merchant_update_shop)
                .delete(merchant_delete_shop),
        )
        .route("/api/merchant/shop/{id}/status", put(merchant_shop_status))
        .merge(channel_routes())
        .merge(qrcode_routes())
        .merge(order_routes())
}

fn channel_routes() -> Router<AppState> {
    Router::new()
        .route("/api/admin/channel/page", get(admin_channel_page))
        .route("/api/admin/channel/list", get(admin_channel_list))
        .route("/api/admin/channel", post(admin_create_channel))
        .route(
            "/api/admin/channel/{id}",
            put(admin_update_channel).delete(admin_delete_channel),
        )
        .route("/api/admin/channel/{id}/status", put(admin_channel_status))
        .route("/api/merchant/channel/list", get(merchant_channel_list))
        .route(
            "/api/merchant/channel/list/{pay_type}",
            get(merchant_channel_list_by_type),
        )
        .route("/api/merchant/channel", post(merchant_create_channel))
        .route(
            "/api/merchant/channel/{id}",
            get(merchant_channel_detail)
                .put(merchant_update_channel)
                .delete(merchant_delete_channel),
        )
        .route(
            "/api/merchant/channel/{id}/status",
            put(merchant_channel_status),
        )
        .route(
            "/api/merchant/channel/{id}/template",
            get(merchant_channel_template),
        )
}

fn qrcode_routes() -> Router<AppState> {
    Router::new()
        .route("/api/admin/qrcode/page", get(admin_qrcode_page))
        .route("/api/admin/qrcode/list", get(admin_qrcode_list))
        .route("/api/admin/qrcode", post(admin_create_qrcode))
        .route(
            "/api/admin/qrcode/{id}",
            put(admin_update_qrcode).delete(admin_delete_qrcode),
        )
        .route("/api/admin/qrcode/{id}/status", put(admin_qrcode_status))
        .route("/api/merchant/qrcode/page", get(merchant_qrcode_page))
        .route("/api/merchant/qrcode/list", get(merchant_qrcode_list))
        .route("/api/merchant/qrcode", post(merchant_create_qrcode))
        .route(
            "/api/merchant/qrcode/{id}",
            put(merchant_update_qrcode).delete(merchant_delete_qrcode),
        )
        .route(
            "/api/merchant/qrcode/{id}/status",
            put(merchant_qrcode_status),
        )
}

fn order_routes() -> Router<AppState> {
    Router::new()
        .route("/api/admin/order/page", get(admin_order_page))
        .route("/api/admin/order/{order_no}", get(admin_order_detail))
        .route(
            "/api/admin/order/{order_no}/confirm",
            post(admin_confirm_order),
        )
        .route("/api/admin/order/{order_no}/close", post(admin_close_order))
        .route(
            "/api/admin/order/{order_no}/notify",
            post(admin_notify_order),
        )
        .route("/api/merchant/order/page", get(merchant_order_page))
        .route("/api/merchant/order/{order_no}", get(merchant_order_detail))
        .route(
            "/api/merchant/order/{order_no}/confirm",
            post(merchant_confirm_order),
        )
        .route(
            "/api/merchant/order/{order_no}/close",
            post(merchant_close_order),
        )
        .route(
            "/api/merchant/order/{order_no}/notify",
            post(merchant_notify_order),
        )
}

#[derive(Debug, Deserialize)]
struct PageQuery {
    #[serde(default = "default_page", deserialize_with = "deserialize_query_i64")]
    current: i64,
    #[serde(default = "default_size", deserialize_with = "deserialize_query_i64")]
    size: i64,
}

fn deserialize_query_i64<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = String::deserialize(deserializer)?;
    value.parse().map_err(serde::de::Error::custom)
}

const fn default_page() -> i64 {
    1
}

const fn default_size() -> i64 {
    10
}

fn normalized_page(current: i64, size: i64) -> (i64, i64, i64) {
    let current = current.max(1);
    let size = size.clamp(1, 100);
    (current, size, (current - 1).saturating_mul(size))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Page<T> {
    records: Vec<T>,
    total: i64,
    size: i64,
    current: i64,
    pages: i64,
}

impl<T> Page<T> {
    fn new(records: Vec<T>, total: i64, size: i64, current: i64) -> Self {
        Self {
            records,
            total,
            size,
            current,
            pages: total.saturating_add(size - 1) / size,
        }
    }
}

#[derive(FromRow)]
struct MerchantRow {
    id: i64,
    merchant_no: String,
    merchant_name: String,
    username: String,
    contact_name: Option<String>,
    contact_phone: Option<String>,
    contact_email: Option<String>,
    api_key: String,
    api_public_key: Option<String>,
    notify_url: Option<String>,
    return_url: Option<String>,
    total_amount_cents: i64,
    total_count: i64,
    status: i64,
    remark: Option<String>,
    last_login_time: Option<i64>,
    last_login_ip: Option<String>,
    create_time: i64,
    update_time: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct MerchantView {
    id: i64,
    merchant_no: String,
    merchant_name: String,
    username: String,
    contact_name: Option<String>,
    contact_phone: Option<String>,
    contact_email: Option<String>,
    api_key: String,
    api_public_key: Option<String>,
    signature_algorithm: &'static str,
    notify_url: Option<String>,
    return_url: Option<String>,
    total_amount: Money,
    total_count: i64,
    status: i64,
    remark: Option<String>,
    last_login_time: Option<String>,
    last_login_ip: Option<String>,
    create_time: Option<String>,
    update_time: Option<String>,
}

impl From<MerchantRow> for MerchantView {
    fn from(row: MerchantRow) -> Self {
        Self {
            id: row.id,
            merchant_no: row.merchant_no,
            merchant_name: row.merchant_name,
            username: row.username,
            contact_name: row.contact_name,
            contact_phone: row.contact_phone,
            contact_email: row.contact_email,
            api_key: row.api_key,
            api_public_key: row.api_public_key,
            signature_algorithm: SIGNATURE_ALGORITHM,
            notify_url: row.notify_url,
            return_url: row.return_url,
            total_amount: Money::from_cents(row.total_amount_cents),
            total_count: row.total_count,
            status: row.status,
            remark: row.remark,
            last_login_time: format_time(row.last_login_time),
            last_login_ip: row.last_login_ip,
            create_time: format_time(Some(row.create_time)),
            update_time: format_time(Some(row.update_time)),
        }
    }
}

const MERCHANT_SELECT: &str = "SELECT id, merchant_no, merchant_name, username, contact_name, contact_phone, \
     contact_email, api_key, api_public_key, notify_url, return_url, total_amount_cents, \
     total_count, status, remark, last_login_time, last_login_ip, create_time, update_time \
     FROM fp_merchant";

pub(super) async fn fetch_merchant(state: &AppState, id: i64) -> Result<MerchantView, AppError> {
    sqlx::query_as::<_, MerchantRow>(&format!("{MERCHANT_SELECT} WHERE id = ? AND deleted = 0"))
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .map(Into::into)
        .ok_or_else(|| AppError::Business("商户不存在".into()))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MerchantPageQuery {
    #[serde(flatten)]
    page: PageQuery,
    merchant_name: Option<String>,
    status: Option<i64>,
}

async fn admin_merchant_page(
    State(state): State<AppState>,
    user: AuthUser,
    Query(query): Query<MerchantPageQuery>,
) -> Result<Json<ApiResponse<Page<MerchantView>>>, AppError> {
    user.require_admin()?;
    let (current, size, offset) = normalized_page(query.page.current, query.page.size);
    let name = query
        .merchant_name
        .filter(|value| !value.trim().is_empty())
        .map(|value| format!("%{}%", value.trim()));
    let rows = sqlx::query_as::<_, MerchantRow>(&format!(
        "{MERCHANT_SELECT} WHERE deleted = 0 AND (? IS NULL OR merchant_name LIKE ?) \
         AND (? IS NULL OR status = ?) ORDER BY create_time DESC LIMIT ? OFFSET ?"
    ))
    .bind(&name)
    .bind(&name)
    .bind(query.status)
    .bind(query.status)
    .bind(size)
    .bind(offset)
    .fetch_all(&state.pool)
    .await?;
    let total = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM fp_merchant WHERE deleted = 0 \
         AND (? IS NULL OR merchant_name LIKE ?) AND (? IS NULL OR status = ?)",
    )
    .bind(&name)
    .bind(&name)
    .bind(query.status)
    .bind(query.status)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::success(Page::new(
        rows.into_iter().map(Into::into).collect(),
        total,
        size,
        current,
    ))))
}

async fn admin_merchant_list(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<ApiResponse<Vec<MerchantView>>>, AppError> {
    user.require_admin()?;
    let rows = sqlx::query_as::<_, MerchantRow>(&format!(
        "{MERCHANT_SELECT} WHERE deleted = 0 AND status = 1 ORDER BY create_time DESC"
    ))
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::success(
        rows.into_iter().map(Into::into).collect(),
    )))
}

async fn admin_merchant_detail(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> Result<Json<ApiResponse<MerchantView>>, AppError> {
    user.require_admin()?;
    Ok(Json(ApiResponse::success(
        fetch_merchant(&state, id).await?,
    )))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MerchantInput {
    merchant_name: String,
    username: String,
    password: Option<String>,
    contact_name: Option<String>,
    contact_phone: Option<String>,
    contact_email: Option<String>,
    notify_url: Option<String>,
    return_url: Option<String>,
    remark: Option<String>,
}

async fn admin_create_merchant(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<MerchantInput>,
) -> Result<Json<ApiResponse<MerchantView>>, AppError> {
    user.require_admin()?;
    validate_required(&input.merchant_name, "商户名称不能为空")?;
    validate_required(&input.username, "登录账号不能为空")?;
    let raw_password = input
        .password
        .as_deref()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::Business("登录密码不能为空".into()))?;
    let now = Utc::now().timestamp();
    let merchant_no = random_prefixed("M", 15);
    let api_key = random_prefixed("AK", 30);
    let listener_secret = random_string(48);
    let result = sqlx::query(
        "INSERT INTO fp_merchant \
         (merchant_no, merchant_name, username, password, contact_name, contact_phone, \
          contact_email, api_key, api_secret, api_public_key, notify_url, return_url, status, remark, \
          create_time, update_time) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1, ?, ?, ?)",
    )
    .bind(merchant_no)
    .bind(input.merchant_name.trim())
    .bind(input.username.trim())
    .bind(hash_password(raw_password)?)
    .bind(input.contact_name)
    .bind(input.contact_phone)
    .bind(input.contact_email)
    .bind(api_key)
    .bind(listener_secret)
    .bind(None::<String>)
    .bind(input.notify_url)
    .bind(input.return_url)
    .bind(input.remark)
    .bind(now)
    .bind(now)
    .execute(&state.pool)
    .await;
    let result = map_unique(result, "用户名已存在")?;
    let merchant = fetch_merchant(&state, result.last_insert_rowid()).await?;
    Ok(Json(ApiResponse::success(merchant)))
}

async fn admin_update_merchant(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Json(input): Json<MerchantInput>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    user.require_admin()?;
    fetch_merchant(&state, id).await?;
    let password = match input.password.as_deref().filter(|value| !value.is_empty()) {
        Some(value) => Some(hash_password(value)?),
        None => None,
    };
    let result = sqlx::query(
        "UPDATE fp_merchant SET merchant_name = ?, username = ?, \
         password = COALESCE(?, password), contact_name = ?, contact_phone = ?, \
         contact_email = ?, notify_url = ?, return_url = ?, remark = ?, update_time = ? \
         WHERE id = ? AND deleted = 0",
    )
    .bind(input.merchant_name.trim())
    .bind(input.username.trim())
    .bind(password)
    .bind(input.contact_name)
    .bind(input.contact_phone)
    .bind(input.contact_email)
    .bind(input.notify_url)
    .bind(input.return_url)
    .bind(input.remark)
    .bind(Utc::now().timestamp())
    .bind(id)
    .execute(&state.pool)
    .await;
    map_unique(result, "用户名已被使用")?;
    Ok(Json(ApiResponse::success(())))
}

#[derive(Debug, Deserialize)]
struct StatusQuery {
    status: i64,
}

async fn admin_merchant_status(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Query(query): Query<StatusQuery>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    user.require_admin()?;
    validate_status(query.status, true)?;
    ensure_updated(
        &sqlx::query(
            "UPDATE fp_merchant SET status = ?, update_time = ? WHERE id = ? AND deleted = 0",
        )
        .bind(query.status)
        .bind(Utc::now().timestamp())
        .bind(id)
        .execute(&state.pool)
        .await?,
        "商户不存在",
    )?;
    Ok(Json(ApiResponse::success(())))
}

pub(super) async fn set_public_key(
    state: &AppState,
    id: i64,
    public_key: &str,
) -> Result<MerchantView, AppError> {
    let public_key =
        normalize_public_key(public_key).map_err(|error| AppError::Business(error.to_string()))?;
    ensure_updated(
        &sqlx::query(
            "UPDATE fp_merchant SET api_public_key = ?, update_time = ? \
             WHERE id = ? AND deleted = 0",
        )
        .bind(public_key)
        .bind(Utc::now().timestamp())
        .bind(id)
        .execute(&state.pool)
        .await?,
        "商户不存在",
    )?;
    fetch_merchant(state, id).await
}

#[derive(Debug, FromRow)]
struct ShopRow {
    id: i64,
    merchant_id: i64,
    shop_no: String,
    shop_name: String,
    description: Option<String>,
    contact_name: Option<String>,
    contact_phone: Option<String>,
    total_amount_cents: i64,
    total_count: i64,
    status: i64,
    create_time: i64,
    update_time: i64,
    merchant_name: String,
    qrcode_count: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ShopView {
    id: i64,
    merchant_id: i64,
    shop_no: String,
    shop_name: String,
    description: Option<String>,
    contact_name: Option<String>,
    contact_phone: Option<String>,
    total_amount: Money,
    total_count: i64,
    status: i64,
    create_time: Option<String>,
    update_time: Option<String>,
    merchant_name: String,
    qrcode_count: i64,
}

impl From<ShopRow> for ShopView {
    fn from(row: ShopRow) -> Self {
        Self {
            id: row.id,
            merchant_id: row.merchant_id,
            shop_no: row.shop_no,
            shop_name: row.shop_name,
            description: row.description,
            contact_name: row.contact_name,
            contact_phone: row.contact_phone,
            total_amount: Money::from_cents(row.total_amount_cents),
            total_count: row.total_count,
            status: row.status,
            create_time: format_time(Some(row.create_time)),
            update_time: format_time(Some(row.update_time)),
            merchant_name: row.merchant_name,
            qrcode_count: row.qrcode_count,
        }
    }
}

const SHOP_SELECT: &str = "SELECT s.id, s.merchant_id, s.shop_no, s.shop_name, s.description, s.contact_name, \
     s.contact_phone, s.total_amount_cents, s.total_count, s.status, s.create_time, \
     s.update_time, m.merchant_name, \
     (SELECT COUNT(*) FROM fp_pay_qrcode q WHERE q.shop_id = s.id AND q.deleted = 0) AS qrcode_count \
     FROM fp_shop s JOIN fp_merchant m ON m.id = s.merchant_id";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ShopPageQuery {
    #[serde(flatten)]
    page: PageQuery,
    merchant_id: Option<i64>,
    shop_name: Option<String>,
}

async fn admin_shop_page(
    State(state): State<AppState>,
    user: AuthUser,
    Query(query): Query<ShopPageQuery>,
) -> Result<Json<ApiResponse<Page<ShopView>>>, AppError> {
    user.require_admin()?;
    shop_page(&state, query, None).await
}

async fn merchant_shop_page(
    State(state): State<AppState>,
    user: AuthUser,
    Query(mut query): Query<ShopPageQuery>,
) -> Result<Json<ApiResponse<Page<ShopView>>>, AppError> {
    let merchant_id = user.require_merchant()?;
    query.merchant_id = Some(merchant_id);
    shop_page(&state, query, Some(merchant_id)).await
}

async fn shop_page(
    state: &AppState,
    query: ShopPageQuery,
    forced_merchant: Option<i64>,
) -> Result<Json<ApiResponse<Page<ShopView>>>, AppError> {
    let (current, size, offset) = normalized_page(query.page.current, query.page.size);
    let merchant_id = forced_merchant.or(query.merchant_id);
    let name = query
        .shop_name
        .filter(|value| !value.trim().is_empty())
        .map(|value| format!("%{}%", value.trim()));
    let rows = sqlx::query_as::<_, ShopRow>(&format!(
        "{SHOP_SELECT} WHERE s.deleted = 0 AND (? IS NULL OR s.merchant_id = ?) \
         AND (? IS NULL OR s.shop_name LIKE ?) \
         ORDER BY s.total_amount_cents DESC, s.create_time DESC LIMIT ? OFFSET ?"
    ))
    .bind(merchant_id)
    .bind(merchant_id)
    .bind(&name)
    .bind(&name)
    .bind(size)
    .bind(offset)
    .fetch_all(&state.pool)
    .await?;
    let total = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM fp_shop WHERE deleted = 0 \
         AND (? IS NULL OR merchant_id = ?) AND (? IS NULL OR shop_name LIKE ?)",
    )
    .bind(merchant_id)
    .bind(merchant_id)
    .bind(&name)
    .bind(&name)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::success(Page::new(
        rows.into_iter().map(Into::into).collect(),
        total,
        size,
        current,
    ))))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MerchantFilter {
    merchant_id: Option<i64>,
}

async fn admin_shop_list(
    State(state): State<AppState>,
    user: AuthUser,
    Query(filter): Query<MerchantFilter>,
) -> Result<Json<ApiResponse<Vec<ShopView>>>, AppError> {
    user.require_admin()?;
    shop_list(&state, filter.merchant_id).await
}

async fn merchant_shop_list(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<ApiResponse<Vec<ShopView>>>, AppError> {
    shop_list(&state, Some(user.require_merchant()?)).await
}

async fn shop_list(
    state: &AppState,
    merchant_id: Option<i64>,
) -> Result<Json<ApiResponse<Vec<ShopView>>>, AppError> {
    let rows = sqlx::query_as::<_, ShopRow>(&format!(
        "{SHOP_SELECT} WHERE s.deleted = 0 AND (? IS NULL OR s.merchant_id = ?) \
         ORDER BY s.total_amount_cents DESC, s.create_time DESC"
    ))
    .bind(merchant_id)
    .bind(merchant_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::success(
        rows.into_iter().map(Into::into).collect(),
    )))
}

async fn fetch_shop(state: &AppState, id: i64, owner: Option<i64>) -> Result<ShopView, AppError> {
    sqlx::query_as::<_, ShopRow>(&format!(
        "{SHOP_SELECT} WHERE s.id = ? AND s.deleted = 0 AND (? IS NULL OR s.merchant_id = ?)"
    ))
    .bind(id)
    .bind(owner)
    .bind(owner)
    .fetch_optional(&state.pool)
    .await?
    .map(Into::into)
    .ok_or_else(|| AppError::Business("店铺不存在或无权操作".into()))
}

async fn admin_shop_detail(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> Result<Json<ApiResponse<ShopView>>, AppError> {
    user.require_admin()?;
    Ok(Json(ApiResponse::success(
        fetch_shop(&state, id, None).await?,
    )))
}

async fn merchant_shop_detail(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> Result<Json<ApiResponse<ShopView>>, AppError> {
    Ok(Json(ApiResponse::success(
        fetch_shop(&state, id, Some(user.require_merchant()?)).await?,
    )))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ShopInput {
    merchant_id: Option<i64>,
    shop_name: String,
    description: Option<String>,
    contact_name: Option<String>,
    contact_phone: Option<String>,
}

async fn admin_create_shop(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<ShopInput>,
) -> Result<Json<ApiResponse<ShopView>>, AppError> {
    user.require_admin()?;
    let merchant_id = input
        .merchant_id
        .ok_or_else(|| AppError::Business("商户ID不能为空".into()))?;
    create_shop(&state, input, merchant_id).await
}

async fn merchant_create_shop(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<ShopInput>,
) -> Result<Json<ApiResponse<ShopView>>, AppError> {
    let merchant_id = user.require_merchant()?;
    create_shop(&state, input, merchant_id).await
}

async fn create_shop(
    state: &AppState,
    input: ShopInput,
    merchant_id: i64,
) -> Result<Json<ApiResponse<ShopView>>, AppError> {
    validate_required(&input.shop_name, "店铺名称不能为空")?;
    fetch_merchant(state, merchant_id).await?;
    let now = Utc::now().timestamp();
    let result = sqlx::query(
        "INSERT INTO fp_shop (merchant_id, shop_no, shop_name, description, contact_name, \
         contact_phone, status, create_time, update_time) VALUES (?, ?, ?, ?, ?, ?, 1, ?, ?)",
    )
    .bind(merchant_id)
    .bind(random_prefixed("S", 15))
    .bind(input.shop_name.trim())
    .bind(input.description)
    .bind(input.contact_name)
    .bind(input.contact_phone)
    .bind(now)
    .bind(now)
    .execute(&state.pool)
    .await?;
    Ok(Json(ApiResponse::success(
        fetch_shop(state, result.last_insert_rowid(), None).await?,
    )))
}

async fn admin_update_shop(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Json(input): Json<ShopInput>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    user.require_admin()?;
    update_shop(&state, id, input, None).await
}

async fn merchant_update_shop(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Json(input): Json<ShopInput>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    update_shop(&state, id, input, Some(user.require_merchant()?)).await
}

async fn update_shop(
    state: &AppState,
    id: i64,
    input: ShopInput,
    owner: Option<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    fetch_shop(state, id, owner).await?;
    validate_required(&input.shop_name, "店铺名称不能为空")?;
    sqlx::query(
        "UPDATE fp_shop SET shop_name = ?, description = ?, contact_name = ?, \
         contact_phone = ?, update_time = ? WHERE id = ?",
    )
    .bind(input.shop_name.trim())
    .bind(input.description)
    .bind(input.contact_name)
    .bind(input.contact_phone)
    .bind(Utc::now().timestamp())
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(Json(ApiResponse::success(())))
}

async fn admin_shop_status(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Query(query): Query<StatusQuery>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    user.require_admin()?;
    shop_status(&state, id, query.status, None).await
}

async fn merchant_shop_status(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Query(query): Query<StatusQuery>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    shop_status(&state, id, query.status, Some(user.require_merchant()?)).await
}

async fn shop_status(
    state: &AppState,
    id: i64,
    status: i64,
    owner: Option<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    validate_status(status, false)?;
    fetch_shop(state, id, owner).await?;
    sqlx::query("UPDATE fp_shop SET status = ?, update_time = ? WHERE id = ?")
        .bind(status)
        .bind(Utc::now().timestamp())
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

async fn admin_delete_shop(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    user.require_admin()?;
    delete_shop(&state, id, None).await
}

async fn merchant_delete_shop(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    delete_shop(&state, id, Some(user.require_merchant()?)).await
}

async fn delete_shop(
    state: &AppState,
    id: i64,
    owner: Option<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    fetch_shop(state, id, owner).await?;
    let used: i64 = sqlx::query_scalar(
        "SELECT (SELECT COUNT(*) FROM fp_pay_order WHERE shop_id = ?) + \
                (SELECT COUNT(*) FROM fp_pay_qrcode WHERE shop_id = ? AND deleted = 0)",
    )
    .bind(id)
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    if used > 0 {
        return Err(AppError::Business("店铺已有二维码或订单，不能删除".into()));
    }
    sqlx::query("UPDATE fp_shop SET deleted = 1, update_time = ? WHERE id = ?")
        .bind(Utc::now().timestamp())
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

fn random_string(length: usize) -> String {
    rand::rng()
        .sample_iter(Alphanumeric)
        .take(length)
        .map(char::from)
        .collect()
}

fn random_prefixed(prefix: &str, total_length: usize) -> String {
    format!(
        "{prefix}{}",
        random_string(total_length.saturating_sub(prefix.len()))
    )
}

fn validate_required(value: &str, message: &str) -> Result<(), AppError> {
    if value.trim().is_empty() {
        Err(AppError::Business(message.into()))
    } else {
        Ok(())
    }
}

fn validate_status(status: i64, allow_pending: bool) -> Result<(), AppError> {
    if status == 0 || status == 1 || (allow_pending && status == 2) {
        Ok(())
    } else {
        Err(AppError::Business("状态参数不正确".into()))
    }
}

fn ensure_updated(result: &sqlx::sqlite::SqliteQueryResult, message: &str) -> Result<(), AppError> {
    if result.rows_affected() == 0 {
        Err(AppError::Business(message.into()))
    } else {
        Ok(())
    }
}

fn map_unique(
    result: Result<sqlx::sqlite::SqliteQueryResult, sqlx::Error>,
    message: &str,
) -> Result<sqlx::sqlite::SqliteQueryResult, AppError> {
    match result {
        Err(error)
            if error
                .as_database_error()
                .is_some_and(sqlx::error::DatabaseError::is_unique_violation) =>
        {
            Err(AppError::Business(message.into()))
        }
        Err(error) => Err(error.into()),
        Ok(value) => Ok(value),
    }
}

#[derive(Debug, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
struct ChannelView {
    id: i64,
    channel_name: String,
    merchant_id: i64,
    pay_type: String,
    status: i64,
    template: Option<String>,
    remark: Option<String>,
    create_time: Option<String>,
    update_time: Option<String>,
    merchant_name: String,
}

#[derive(Debug, FromRow)]
struct ChannelRow {
    id: i64,
    channel_name: String,
    merchant_id: i64,
    pay_type: String,
    status: i64,
    template: Option<String>,
    remark: Option<String>,
    create_time: i64,
    update_time: i64,
    merchant_name: String,
}

impl From<ChannelRow> for ChannelView {
    fn from(row: ChannelRow) -> Self {
        Self {
            id: row.id,
            channel_name: row.channel_name,
            merchant_id: row.merchant_id,
            pay_type: row.pay_type,
            status: row.status,
            template: row.template.as_deref().map(normalize_channel_template),
            remark: row.remark,
            create_time: format_time(Some(row.create_time)),
            update_time: format_time(Some(row.update_time)),
            merchant_name: row.merchant_name,
        }
    }
}

const CHANNEL_SELECT: &str = "SELECT c.id, c.channel_name, c.merchant_id, c.pay_type, c.status, c.template, \
     c.remark, c.create_time, c.update_time, m.merchant_name \
     FROM fp_merchant_channel c JOIN fp_merchant m ON m.id = c.merchant_id";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChannelPageQuery {
    #[serde(flatten)]
    page: PageQuery,
    merchant_id: Option<i64>,
    pay_type: Option<String>,
    status: Option<i64>,
}

async fn admin_channel_page(
    State(state): State<AppState>,
    user: AuthUser,
    Query(query): Query<ChannelPageQuery>,
) -> Result<Json<ApiResponse<Page<ChannelView>>>, AppError> {
    user.require_admin()?;
    let (current, size, offset) = normalized_page(query.page.current, query.page.size);
    let pay_type = query.pay_type.filter(|value| !value.is_empty());
    let rows = sqlx::query_as::<_, ChannelRow>(&format!(
        "{CHANNEL_SELECT} WHERE c.deleted = 0 AND (? IS NULL OR c.merchant_id = ?) \
         AND (? IS NULL OR c.pay_type = ?) AND (? IS NULL OR c.status = ?) \
         ORDER BY c.create_time DESC LIMIT ? OFFSET ?"
    ))
    .bind(query.merchant_id)
    .bind(query.merchant_id)
    .bind(&pay_type)
    .bind(&pay_type)
    .bind(query.status)
    .bind(query.status)
    .bind(size)
    .bind(offset)
    .fetch_all(&state.pool)
    .await?;
    let total = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM fp_merchant_channel WHERE deleted = 0 \
         AND (? IS NULL OR merchant_id = ?) AND (? IS NULL OR pay_type = ?) \
         AND (? IS NULL OR status = ?)",
    )
    .bind(query.merchant_id)
    .bind(query.merchant_id)
    .bind(&pay_type)
    .bind(&pay_type)
    .bind(query.status)
    .bind(query.status)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::success(Page::new(
        rows.into_iter().map(Into::into).collect(),
        total,
        size,
        current,
    ))))
}

async fn admin_channel_list(
    State(state): State<AppState>,
    user: AuthUser,
    Query(filter): Query<MerchantFilter>,
) -> Result<Json<ApiResponse<Vec<ChannelView>>>, AppError> {
    user.require_admin()?;
    channel_list(&state, filter.merchant_id, None, false).await
}

async fn merchant_channel_list(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<ApiResponse<Vec<ChannelView>>>, AppError> {
    channel_list(&state, Some(user.require_merchant()?), None, false).await
}

async fn merchant_channel_list_by_type(
    State(state): State<AppState>,
    user: AuthUser,
    Path(pay_type): Path<String>,
) -> Result<Json<ApiResponse<Vec<ChannelView>>>, AppError> {
    channel_list(&state, Some(user.require_merchant()?), Some(pay_type), true).await
}

async fn channel_list(
    state: &AppState,
    merchant_id: Option<i64>,
    pay_type: Option<String>,
    enabled_only: bool,
) -> Result<Json<ApiResponse<Vec<ChannelView>>>, AppError> {
    let rows = sqlx::query_as::<_, ChannelRow>(&format!(
        "{CHANNEL_SELECT} WHERE c.deleted = 0 AND (? IS NULL OR c.merchant_id = ?) \
         AND (? IS NULL OR c.pay_type = ?) AND (? = 0 OR c.status = 1) ORDER BY c.create_time DESC"
    ))
    .bind(merchant_id)
    .bind(merchant_id)
    .bind(&pay_type)
    .bind(&pay_type)
    .bind(i64::from(enabled_only))
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::success(
        rows.into_iter().map(Into::into).collect(),
    )))
}

async fn fetch_channel(
    state: &AppState,
    id: i64,
    owner: Option<i64>,
) -> Result<ChannelView, AppError> {
    sqlx::query_as::<_, ChannelRow>(&format!(
        "{CHANNEL_SELECT} WHERE c.id = ? AND c.deleted = 0 AND (? IS NULL OR c.merchant_id = ?)"
    ))
    .bind(id)
    .bind(owner)
    .bind(owner)
    .fetch_optional(&state.pool)
    .await?
    .map(Into::into)
    .ok_or_else(|| AppError::Business("通道不存在或无权操作".into()))
}

async fn merchant_channel_detail(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> Result<Json<ApiResponse<ChannelView>>, AppError> {
    Ok(Json(ApiResponse::success(
        fetch_channel(&state, id, Some(user.require_merchant()?)).await?,
    )))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChannelInput {
    merchant_id: Option<i64>,
    channel_name: String,
    pay_type: String,
    template: Option<String>,
    remark: Option<String>,
}

async fn admin_create_channel(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<ChannelInput>,
) -> Result<Json<ApiResponse<ChannelView>>, AppError> {
    user.require_admin()?;
    let merchant_id = input
        .merchant_id
        .ok_or_else(|| AppError::Business("商户ID不能为空".into()))?;
    create_channel(&state, input, merchant_id).await
}

async fn merchant_create_channel(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<ChannelInput>,
) -> Result<Json<ApiResponse<ChannelView>>, AppError> {
    let merchant_id = user.require_merchant()?;
    create_channel(&state, input, merchant_id).await
}

async fn create_channel(
    state: &AppState,
    input: ChannelInput,
    merchant_id: i64,
) -> Result<Json<ApiResponse<ChannelView>>, AppError> {
    validate_required(&input.channel_name, "通道名称不能为空")?;
    validate_pay_type(&input.pay_type)?;
    fetch_merchant(state, merchant_id).await?;
    let now = Utc::now().timestamp();
    let result = sqlx::query(
        "INSERT INTO fp_merchant_channel (channel_name, merchant_id, pay_type, status, \
         template, remark, create_time, update_time) VALUES (?, ?, ?, 1, '', ?, ?, ?)",
    )
    .bind(input.channel_name.trim())
    .bind(merchant_id)
    .bind(&input.pay_type)
    .bind(input.remark)
    .bind(now)
    .bind(now)
    .execute(&state.pool)
    .await?;
    let id = result.last_insert_rowid();
    let template = input
        .template
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map_or_else(|| default_channel_template(id), normalize_channel_template);
    sqlx::query("UPDATE fp_merchant_channel SET template = ? WHERE id = ?")
        .bind(template)
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(ApiResponse::success(
        fetch_channel(state, id, None).await?,
    )))
}

async fn admin_update_channel(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Json(input): Json<ChannelInput>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    user.require_admin()?;
    update_channel(&state, id, input, None).await
}

async fn merchant_update_channel(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Json(input): Json<ChannelInput>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    update_channel(&state, id, input, Some(user.require_merchant()?)).await
}

async fn update_channel(
    state: &AppState,
    id: i64,
    input: ChannelInput,
    owner: Option<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    fetch_channel(state, id, owner).await?;
    validate_required(&input.channel_name, "通道名称不能为空")?;
    validate_pay_type(&input.pay_type)?;
    sqlx::query(
        "UPDATE fp_merchant_channel SET channel_name = ?, pay_type = ?, template = ?, \
         remark = ?, update_time = ? WHERE id = ?",
    )
    .bind(input.channel_name.trim())
    .bind(input.pay_type)
    .bind(input.template.as_deref().map(normalize_channel_template))
    .bind(input.remark)
    .bind(Utc::now().timestamp())
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(Json(ApiResponse::success(())))
}

async fn admin_channel_status(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Query(query): Query<StatusQuery>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    user.require_admin()?;
    channel_status(&state, id, query.status, None).await
}

async fn merchant_channel_status(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Query(query): Query<StatusQuery>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    channel_status(&state, id, query.status, Some(user.require_merchant()?)).await
}

async fn channel_status(
    state: &AppState,
    id: i64,
    status: i64,
    owner: Option<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    validate_status(status, false)?;
    fetch_channel(state, id, owner).await?;
    sqlx::query("UPDATE fp_merchant_channel SET status = ?, update_time = ? WHERE id = ?")
        .bind(status)
        .bind(Utc::now().timestamp())
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

async fn admin_delete_channel(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    user.require_admin()?;
    delete_channel(&state, id, None).await
}

async fn merchant_delete_channel(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    delete_channel(&state, id, Some(user.require_merchant()?)).await
}

async fn delete_channel(
    state: &AppState,
    id: i64,
    owner: Option<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    fetch_channel(state, id, owner).await?;
    let used: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM fp_pay_qrcode WHERE channel_id = ? AND deleted = 0",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    if used > 0 {
        return Err(AppError::Business("通道已被二维码使用，不能删除".into()));
    }
    sqlx::query("UPDATE fp_merchant_channel SET deleted = 1, update_time = ? WHERE id = ?")
        .bind(Utc::now().timestamp())
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

async fn merchant_channel_template(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> Result<Json<ApiResponse<String>>, AppError> {
    let channel = fetch_channel(&state, id, Some(user.require_merchant()?)).await?;
    Ok(Json(ApiResponse::success(
        channel
            .template
            .unwrap_or_else(|| default_channel_template(id)),
    )))
}

fn validate_pay_type(pay_type: &str) -> Result<(), AppError> {
    if matches!(pay_type, "wxpay" | "alipay") {
        Ok(())
    } else {
        Err(AppError::Business("不支持的支付类型".into()))
    }
}

fn default_channel_template(id: i64) -> String {
    format!(
        r#"{{"channelId":{id},"title":"[title]","msg":"[org_content]","receiveTime":"[receive_time]","timestamp":"[timestamp]","sign":"[sign]"}}"#
    )
}

fn normalize_channel_template(template: &str) -> String {
    template.replace("[msg]", "[org_content]")
}

#[cfg(test)]
mod channel_template_tests {
    use super::{default_channel_template, normalize_channel_template};

    #[test]
    fn default_template_should_forward_original_notification_content() {
        assert_eq!(
            default_channel_template(42),
            r#"{"channelId":42,"title":"[title]","msg":"[org_content]","receiveTime":"[receive_time]","timestamp":"[timestamp]","sign":"[sign]"}"#
        );
    }

    #[test]
    fn legacy_template_should_be_normalized_before_being_returned() {
        assert_eq!(
            normalize_channel_template(r#"{"msg":"[msg]"}"#),
            r#"{"msg":"[org_content]"}"#
        );
    }
}

#[derive(Debug, FromRow)]
struct QrcodeRow {
    id: i64,
    merchant_id: i64,
    channel_id: Option<i64>,
    shop_id: i64,
    pay_type: String,
    qrcode_name: Option<String>,
    qrcode_url: Option<String>,
    total_amount_cents: i64,
    total_count: i64,
    status: i64,
    sort_weight: i64,
    create_time: i64,
    update_time: i64,
    shop_name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct QrcodeView {
    id: i64,
    merchant_id: i64,
    channel_id: Option<i64>,
    shop_id: i64,
    pay_type: String,
    qrcode_name: Option<String>,
    qrcode_url: Option<String>,
    total_amount: Money,
    total_count: i64,
    status: i64,
    sort_weight: i64,
    create_time: Option<String>,
    update_time: Option<String>,
    shop_name: String,
}

impl From<QrcodeRow> for QrcodeView {
    fn from(row: QrcodeRow) -> Self {
        Self {
            id: row.id,
            merchant_id: row.merchant_id,
            channel_id: row.channel_id,
            shop_id: row.shop_id,
            pay_type: row.pay_type,
            qrcode_name: row.qrcode_name,
            qrcode_url: row.qrcode_url,
            total_amount: Money::from_cents(row.total_amount_cents),
            total_count: row.total_count,
            status: row.status,
            sort_weight: row.sort_weight,
            create_time: format_time(Some(row.create_time)),
            update_time: format_time(Some(row.update_time)),
            shop_name: row.shop_name,
        }
    }
}

const QRCODE_SELECT: &str = "SELECT q.id, q.merchant_id, q.channel_id, q.shop_id, q.pay_type, q.qrcode_name, \
     q.qrcode_url, q.total_amount_cents, q.total_count, q.status, q.sort_weight, \
     q.create_time, q.update_time, s.shop_name FROM fp_pay_qrcode q \
     JOIN fp_shop s ON s.id = q.shop_id";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct QrcodePageQuery {
    #[serde(flatten)]
    page: PageQuery,
    merchant_id: Option<i64>,
    shop_id: Option<i64>,
    pay_type: Option<String>,
}

async fn admin_qrcode_page(
    State(state): State<AppState>,
    user: AuthUser,
    Query(query): Query<QrcodePageQuery>,
) -> Result<Json<ApiResponse<Page<QrcodeView>>>, AppError> {
    user.require_admin()?;
    qrcode_page(&state, query, None).await
}

async fn merchant_qrcode_page(
    State(state): State<AppState>,
    user: AuthUser,
    Query(mut query): Query<QrcodePageQuery>,
) -> Result<Json<ApiResponse<Page<QrcodeView>>>, AppError> {
    let merchant_id = user.require_merchant()?;
    query.merchant_id = Some(merchant_id);
    qrcode_page(&state, query, Some(merchant_id)).await
}

async fn qrcode_page(
    state: &AppState,
    query: QrcodePageQuery,
    forced_merchant: Option<i64>,
) -> Result<Json<ApiResponse<Page<QrcodeView>>>, AppError> {
    let (current, size, offset) = normalized_page(query.page.current, query.page.size);
    let merchant_id = forced_merchant.or(query.merchant_id);
    let pay_type = query.pay_type.filter(|value| !value.is_empty());
    let rows = sqlx::query_as::<_, QrcodeRow>(&format!(
        "{QRCODE_SELECT} WHERE q.deleted = 0 AND (? IS NULL OR q.merchant_id = ?) \
         AND (? IS NULL OR q.shop_id = ?) AND (? IS NULL OR q.pay_type = ?) \
         ORDER BY q.sort_weight DESC, q.create_time DESC LIMIT ? OFFSET ?"
    ))
    .bind(merchant_id)
    .bind(merchant_id)
    .bind(query.shop_id)
    .bind(query.shop_id)
    .bind(&pay_type)
    .bind(&pay_type)
    .bind(size)
    .bind(offset)
    .fetch_all(&state.pool)
    .await?;
    let total = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM fp_pay_qrcode WHERE deleted = 0 \
         AND (? IS NULL OR merchant_id = ?) AND (? IS NULL OR shop_id = ?) \
         AND (? IS NULL OR pay_type = ?)",
    )
    .bind(merchant_id)
    .bind(merchant_id)
    .bind(query.shop_id)
    .bind(query.shop_id)
    .bind(&pay_type)
    .bind(&pay_type)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::success(Page::new(
        rows.into_iter().map(Into::into).collect(),
        total,
        size,
        current,
    ))))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ShopFilter {
    shop_id: i64,
}

async fn admin_qrcode_list(
    State(state): State<AppState>,
    user: AuthUser,
    Query(filter): Query<ShopFilter>,
) -> Result<Json<ApiResponse<Vec<QrcodeView>>>, AppError> {
    user.require_admin()?;
    qrcode_list(&state, filter.shop_id, None).await
}

async fn merchant_qrcode_list(
    State(state): State<AppState>,
    user: AuthUser,
    Query(filter): Query<ShopFilter>,
) -> Result<Json<ApiResponse<Vec<QrcodeView>>>, AppError> {
    qrcode_list(&state, filter.shop_id, Some(user.require_merchant()?)).await
}

async fn qrcode_list(
    state: &AppState,
    shop_id: i64,
    owner: Option<i64>,
) -> Result<Json<ApiResponse<Vec<QrcodeView>>>, AppError> {
    let rows = sqlx::query_as::<_, QrcodeRow>(&format!(
        "{QRCODE_SELECT} WHERE q.deleted = 0 AND q.shop_id = ? \
         AND (? IS NULL OR q.merchant_id = ?) ORDER BY q.sort_weight DESC, q.create_time DESC"
    ))
    .bind(shop_id)
    .bind(owner)
    .bind(owner)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::success(
        rows.into_iter().map(Into::into).collect(),
    )))
}

async fn fetch_qrcode_owner(state: &AppState, id: i64) -> Result<i64, AppError> {
    sqlx::query_scalar("SELECT merchant_id FROM fp_pay_qrcode WHERE id = ? AND deleted = 0")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::Business("二维码不存在".into()))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct QrcodeInput {
    shop_id: i64,
    channel_id: i64,
    pay_type: Option<String>,
    qrcode_name: Option<String>,
    qrcode_url: Option<String>,
    sort_weight: Option<i64>,
}

async fn admin_create_qrcode(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<QrcodeInput>,
) -> Result<Json<ApiResponse<QrcodeView>>, AppError> {
    user.require_admin()?;
    let merchant_id: i64 =
        sqlx::query_scalar("SELECT merchant_id FROM fp_shop WHERE id = ? AND deleted = 0")
            .bind(input.shop_id)
            .fetch_optional(&state.pool)
            .await?
            .ok_or_else(|| AppError::Business("店铺不存在".into()))?;
    create_qrcode(&state, input, merchant_id).await
}

async fn merchant_create_qrcode(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<QrcodeInput>,
) -> Result<Json<ApiResponse<QrcodeView>>, AppError> {
    create_qrcode(&state, input, user.require_merchant()?).await
}

async fn create_qrcode(
    state: &AppState,
    input: QrcodeInput,
    merchant_id: i64,
) -> Result<Json<ApiResponse<QrcodeView>>, AppError> {
    let shop = fetch_shop(state, input.shop_id, Some(merchant_id)).await?;
    let channel = fetch_channel(state, input.channel_id, Some(merchant_id)).await?;
    if channel.status != 1 {
        return Err(AppError::Business("通道未启用".into()));
    }
    if input
        .pay_type
        .as_deref()
        .is_some_and(|value| value != channel.pay_type)
    {
        return Err(AppError::Business("支付类型与通道不匹配".into()));
    }
    let now = Utc::now().timestamp();
    let result = sqlx::query(
        "INSERT INTO fp_pay_qrcode (merchant_id, channel_id, shop_id, pay_type, qrcode_name, \
         qrcode_url, status, sort_weight, create_time, update_time) \
         VALUES (?, ?, ?, ?, ?, ?, 1, ?, ?, ?)",
    )
    .bind(merchant_id)
    .bind(input.channel_id)
    .bind(shop.id)
    .bind(channel.pay_type)
    .bind(input.qrcode_name)
    .bind(input.qrcode_url)
    .bind(input.sort_weight.unwrap_or(0))
    .bind(now)
    .bind(now)
    .execute(&state.pool)
    .await?;
    let id = result.last_insert_rowid();
    let row = sqlx::query_as::<_, QrcodeRow>(&format!("{QRCODE_SELECT} WHERE q.id = ?"))
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(ApiResponse::success(row.into())))
}

async fn admin_update_qrcode(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Json(input): Json<QrcodeInput>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    user.require_admin()?;
    update_qrcode(&state, id, input, None).await
}

async fn merchant_update_qrcode(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Json(input): Json<QrcodeInput>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    update_qrcode(&state, id, input, Some(user.require_merchant()?)).await
}

async fn update_qrcode(
    state: &AppState,
    id: i64,
    input: QrcodeInput,
    owner: Option<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    let actual_owner = fetch_qrcode_owner(state, id).await?;
    if owner.is_some_and(|value| value != actual_owner) {
        return Err(AppError::Business("无权操作此二维码".into()));
    }
    fetch_shop(state, input.shop_id, Some(actual_owner)).await?;
    let channel = fetch_channel(state, input.channel_id, Some(actual_owner)).await?;
    if input
        .pay_type
        .as_deref()
        .is_some_and(|value| value != channel.pay_type)
    {
        return Err(AppError::Business("支付类型与通道不匹配".into()));
    }
    sqlx::query(
        "UPDATE fp_pay_qrcode SET channel_id = ?, shop_id = ?, pay_type = ?, \
         qrcode_name = ?, qrcode_url = COALESCE(?, qrcode_url), sort_weight = ?, update_time = ? \
         WHERE id = ?",
    )
    .bind(input.channel_id)
    .bind(input.shop_id)
    .bind(channel.pay_type)
    .bind(input.qrcode_name)
    .bind(input.qrcode_url)
    .bind(input.sort_weight.unwrap_or(0))
    .bind(Utc::now().timestamp())
    .bind(id)
    .execute(&state.pool)
    .await?;
    Ok(Json(ApiResponse::success(())))
}

async fn admin_qrcode_status(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Query(query): Query<StatusQuery>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    user.require_admin()?;
    qrcode_status(&state, id, query.status, None).await
}

async fn merchant_qrcode_status(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Query(query): Query<StatusQuery>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    qrcode_status(&state, id, query.status, Some(user.require_merchant()?)).await
}

async fn qrcode_status(
    state: &AppState,
    id: i64,
    status: i64,
    owner: Option<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    validate_status(status, false)?;
    let actual_owner = fetch_qrcode_owner(state, id).await?;
    if owner.is_some_and(|value| value != actual_owner) {
        return Err(AppError::Business("无权操作此二维码".into()));
    }
    sqlx::query("UPDATE fp_pay_qrcode SET status = ?, update_time = ? WHERE id = ?")
        .bind(status)
        .bind(Utc::now().timestamp())
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

async fn admin_delete_qrcode(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    user.require_admin()?;
    delete_qrcode(&state, id, None).await
}

async fn merchant_delete_qrcode(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    delete_qrcode(&state, id, Some(user.require_merchant()?)).await
}

async fn delete_qrcode(
    state: &AppState,
    id: i64,
    owner: Option<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    let actual_owner = fetch_qrcode_owner(state, id).await?;
    if owner.is_some_and(|value| value != actual_owner) {
        return Err(AppError::Business("无权操作此二维码".into()));
    }
    let used: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM fp_pay_order WHERE qrcode_id = ?")
        .bind(id)
        .fetch_one(&state.pool)
        .await?;
    if used > 0 {
        return Err(AppError::Business("二维码已有订单，不能删除".into()));
    }
    sqlx::query("UPDATE fp_pay_qrcode SET deleted = 1, update_time = ? WHERE id = ?")
        .bind(Utc::now().timestamp())
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

#[derive(Debug, FromRow)]
struct OrderRow {
    id: i64,
    order_no: String,
    out_trade_no: String,
    merchant_id: i64,
    shop_id: Option<i64>,
    qrcode_id: Option<i64>,
    pay_type: String,
    pay_method: String,
    amount_cents: i64,
    pay_amount_cents: Option<i64>,
    subject: String,
    status: i64,
    notify_url: Option<String>,
    return_url: Option<String>,
    notify_status: i64,
    notify_count: i64,
    last_notify_time: Option<i64>,
    pay_time: Option<i64>,
    expire_time: i64,
    client_ip: Option<String>,
    ext_param: Option<String>,
    create_time: i64,
    update_time: i64,
    merchant_name: String,
    shop_name: Option<String>,
    shop_no: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct OrderView {
    id: i64,
    order_no: String,
    out_trade_no: String,
    merchant_id: i64,
    shop_id: Option<i64>,
    qrcode_id: Option<i64>,
    pay_type: String,
    pay_method: String,
    amount: Money,
    pay_amount: Option<Money>,
    subject: String,
    status: i64,
    notify_url: Option<String>,
    return_url: Option<String>,
    notify_status: i64,
    notify_count: i64,
    last_notify_time: Option<String>,
    pay_time: Option<String>,
    expire_time: Option<String>,
    client_ip: Option<String>,
    ext_param: Option<String>,
    create_time: Option<String>,
    update_time: Option<String>,
    merchant_name: String,
    shop_name: Option<String>,
    shop_no: Option<String>,
}

impl From<OrderRow> for OrderView {
    fn from(row: OrderRow) -> Self {
        Self {
            id: row.id,
            order_no: row.order_no,
            out_trade_no: row.out_trade_no,
            merchant_id: row.merchant_id,
            shop_id: row.shop_id,
            qrcode_id: row.qrcode_id,
            pay_type: row.pay_type,
            pay_method: row.pay_method,
            amount: Money::from_cents(row.amount_cents),
            pay_amount: row.pay_amount_cents.map(Money::from_cents),
            subject: row.subject,
            status: row.status,
            notify_url: row.notify_url,
            return_url: row.return_url,
            notify_status: row.notify_status,
            notify_count: row.notify_count,
            last_notify_time: format_time(row.last_notify_time),
            pay_time: format_time(row.pay_time),
            expire_time: format_time(Some(row.expire_time)),
            client_ip: row.client_ip,
            ext_param: row.ext_param,
            create_time: format_time(Some(row.create_time)),
            update_time: format_time(Some(row.update_time)),
            merchant_name: row.merchant_name,
            shop_name: row.shop_name,
            shop_no: row.shop_no,
        }
    }
}

const ORDER_SELECT: &str = "SELECT o.id, o.order_no, o.out_trade_no, o.merchant_id, o.shop_id, o.qrcode_id, \
     o.pay_type, o.pay_method, o.amount_cents, o.pay_amount_cents, o.subject, o.status, \
     o.notify_url, o.return_url, o.notify_status, o.notify_count, o.last_notify_time, \
     o.pay_time, o.expire_time, o.client_ip, o.ext_param, o.create_time, o.update_time, \
     m.merchant_name, s.shop_name, s.shop_no FROM fp_pay_order o \
     JOIN fp_merchant m ON m.id = o.merchant_id LEFT JOIN fp_shop s ON s.id = o.shop_id";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OrderPageQuery {
    #[serde(flatten)]
    page: PageQuery,
    merchant_id: Option<i64>,
    shop_id: Option<i64>,
    order_no: Option<String>,
    status: Option<i64>,
}

async fn admin_order_page(
    State(state): State<AppState>,
    user: AuthUser,
    Query(query): Query<OrderPageQuery>,
) -> Result<Json<ApiResponse<Page<OrderView>>>, AppError> {
    user.require_admin()?;
    order_page(&state, query, None).await
}

async fn merchant_order_page(
    State(state): State<AppState>,
    user: AuthUser,
    Query(mut query): Query<OrderPageQuery>,
) -> Result<Json<ApiResponse<Page<OrderView>>>, AppError> {
    let merchant_id = user.require_merchant()?;
    query.merchant_id = Some(merchant_id);
    order_page(&state, query, Some(merchant_id)).await
}

async fn order_page(
    state: &AppState,
    query: OrderPageQuery,
    forced_merchant: Option<i64>,
) -> Result<Json<ApiResponse<Page<OrderView>>>, AppError> {
    expire_orders(state).await?;
    let (current, size, offset) = normalized_page(query.page.current, query.page.size);
    let merchant_id = forced_merchant.or(query.merchant_id);
    let order_no = query
        .order_no
        .filter(|value| !value.trim().is_empty())
        .map(|value| format!("%{}%", value.trim()));
    let rows = sqlx::query_as::<_, OrderRow>(&format!(
        "{ORDER_SELECT} WHERE (? IS NULL OR o.merchant_id = ?) \
         AND (? IS NULL OR o.shop_id = ?) AND (? IS NULL OR o.status = ?) \
         AND (? IS NULL OR o.order_no LIKE ? OR o.out_trade_no LIKE ?) \
         ORDER BY o.create_time DESC LIMIT ? OFFSET ?"
    ))
    .bind(merchant_id)
    .bind(merchant_id)
    .bind(query.shop_id)
    .bind(query.shop_id)
    .bind(query.status)
    .bind(query.status)
    .bind(&order_no)
    .bind(&order_no)
    .bind(&order_no)
    .bind(size)
    .bind(offset)
    .fetch_all(&state.pool)
    .await?;
    let total = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM fp_pay_order WHERE (? IS NULL OR merchant_id = ?) \
         AND (? IS NULL OR shop_id = ?) AND (? IS NULL OR status = ?) \
         AND (? IS NULL OR order_no LIKE ? OR out_trade_no LIKE ?)",
    )
    .bind(merchant_id)
    .bind(merchant_id)
    .bind(query.shop_id)
    .bind(query.shop_id)
    .bind(query.status)
    .bind(query.status)
    .bind(&order_no)
    .bind(&order_no)
    .bind(&order_no)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(ApiResponse::success(Page::new(
        rows.into_iter().map(Into::into).collect(),
        total,
        size,
        current,
    ))))
}

async fn fetch_order(
    state: &AppState,
    order_no: &str,
    owner: Option<i64>,
) -> Result<OrderRow, AppError> {
    expire_orders(state).await?;
    sqlx::query_as::<_, OrderRow>(&format!(
        "{ORDER_SELECT} WHERE o.order_no = ? AND (? IS NULL OR o.merchant_id = ?)"
    ))
    .bind(order_no)
    .bind(owner)
    .bind(owner)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::Business("订单不存在或无权操作".into()))
}

async fn admin_order_detail(
    State(state): State<AppState>,
    user: AuthUser,
    Path(order_no): Path<String>,
) -> Result<Json<ApiResponse<OrderView>>, AppError> {
    user.require_admin()?;
    Ok(Json(ApiResponse::success(
        fetch_order(&state, &order_no, None).await?.into(),
    )))
}

async fn merchant_order_detail(
    State(state): State<AppState>,
    user: AuthUser,
    Path(order_no): Path<String>,
) -> Result<Json<ApiResponse<OrderView>>, AppError> {
    Ok(Json(ApiResponse::success(
        fetch_order(&state, &order_no, Some(user.require_merchant()?))
            .await?
            .into(),
    )))
}

async fn admin_confirm_order(
    State(state): State<AppState>,
    user: AuthUser,
    Path(order_no): Path<String>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    user.require_admin()?;
    confirm_order(&state, &order_no, None).await
}

async fn merchant_confirm_order(
    State(state): State<AppState>,
    user: AuthUser,
    Path(order_no): Path<String>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    confirm_order(&state, &order_no, Some(user.require_merchant()?)).await
}

async fn confirm_order(
    state: &AppState,
    order_no: &str,
    owner: Option<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    let order = fetch_order(state, order_no, owner).await?;
    if order.status != 0 {
        return Err(AppError::Business("订单状态不正确".into()));
    }
    let now = Utc::now().timestamp();
    let mut transaction = state.pool.begin().await?;
    let result = sqlx::query(
        "UPDATE fp_pay_order SET status = 1, pay_amount_cents = amount_cents, \
         pay_time = ?, update_time = ? WHERE id = ? AND status = 0",
    )
    .bind(now)
    .bind(now)
    .bind(order.id)
    .execute(&mut *transaction)
    .await?;
    if result.rows_affected() == 0 {
        transaction.rollback().await?;
        return Err(AppError::Business("订单状态已改变".into()));
    }
    sqlx::query(
        "UPDATE fp_merchant SET total_amount_cents = total_amount_cents + ?, \
         total_count = total_count + 1, update_time = ? WHERE id = ?",
    )
    .bind(order.amount_cents)
    .bind(now)
    .bind(order.merchant_id)
    .execute(&mut *transaction)
    .await?;
    if let Some(shop_id) = order.shop_id {
        sqlx::query(
            "UPDATE fp_shop SET total_amount_cents = total_amount_cents + ?, \
             total_count = total_count + 1, update_time = ? WHERE id = ?",
        )
        .bind(order.amount_cents)
        .bind(now)
        .bind(shop_id)
        .execute(&mut *transaction)
        .await?;
    }
    if let Some(qrcode_id) = order.qrcode_id {
        sqlx::query(
            "UPDATE fp_pay_qrcode SET total_amount_cents = total_amount_cents + ?, \
             total_count = total_count + 1, update_time = ? WHERE id = ?",
        )
        .bind(order.amount_cents)
        .bind(now)
        .bind(qrcode_id)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    spawn_delivery(state.clone(), order_no.to_owned());
    Ok(Json(ApiResponse::success(())))
}

async fn admin_close_order(
    State(state): State<AppState>,
    user: AuthUser,
    Path(order_no): Path<String>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    user.require_admin()?;
    close_order(&state, &order_no, None).await
}

async fn merchant_close_order(
    State(state): State<AppState>,
    user: AuthUser,
    Path(order_no): Path<String>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    close_order(&state, &order_no, Some(user.require_merchant()?)).await
}

async fn close_order(
    state: &AppState,
    order_no: &str,
    owner: Option<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    let order = fetch_order(state, order_no, owner).await?;
    if order.status != 0 {
        return Err(AppError::Business("订单状态不正确".into()));
    }
    sqlx::query("UPDATE fp_pay_order SET status = 3, update_time = ? WHERE id = ? AND status = 0")
        .bind(Utc::now().timestamp())
        .bind(order.id)
        .execute(&state.pool)
        .await?;
    Ok(Json(ApiResponse::success(())))
}

async fn admin_notify_order(
    State(state): State<AppState>,
    user: AuthUser,
    Path(order_no): Path<String>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    user.require_admin()?;
    notify_order(&state, &order_no, None).await
}

async fn merchant_notify_order(
    State(state): State<AppState>,
    user: AuthUser,
    Path(order_no): Path<String>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    notify_order(&state, &order_no, Some(user.require_merchant()?)).await
}

async fn notify_order(
    state: &AppState,
    order_no: &str,
    owner: Option<i64>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    let order = fetch_order(state, order_no, owner).await?;
    if order.status != 1 {
        return Err(AppError::Business("只有已支付订单可以发送通知".into()));
    }
    if order.notify_url.as_deref().is_none_or(str::is_empty) {
        return Err(AppError::Business("订单未配置回调地址".into()));
    }
    spawn_delivery(state.clone(), order_no.to_owned());
    Ok(Json(ApiResponse::success(())))
}

async fn expire_orders(state: &AppState) -> Result<(), AppError> {
    let now = Utc::now().timestamp();
    sqlx::query(
        "UPDATE fp_pay_order SET status = 2, update_time = ? WHERE status = 0 AND expire_time <= ?",
    )
    .bind(now)
    .bind(now)
    .execute(&state.pool)
    .await?;
    Ok(())
}
