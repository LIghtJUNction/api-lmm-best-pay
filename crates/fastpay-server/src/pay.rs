//! Public payment routes retained from the legacy service.

use std::collections::BTreeMap;

use axum::{
    Json, Router,
    extract::{Form, Path, Query, State},
    http::HeaderMap,
    response::{IntoResponse, Redirect},
    routing::{get, post},
};
use chrono::Utc;
use rand::Rng;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::{AppState, error::AppError, money::Money, response::ApiResponse, sign::verify_sign};

const REQUEST_MAX_AGE_SECONDS: i64 = 300;

/// Routes for order creation and public payment status.
pub fn pay_routes() -> Router<AppState> {
    Router::new()
        .route("/api/pay/create", post(create_order))
        .route("/api/pay/submit", post(submit_order))
        .route("/api/pay/query", get(query_order))
        .route("/api/pay/page/{order_no}", get(payment_page))
        .route("/api/pay/status/{order_no}", get(payment_status))
        .route("/api/pay/result/{order_no}", get(payment_result))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateOrder {
    merchant_no: String,
    out_trade_no: String,
    shop_no: String,
    amount: Money,
    subject: String,
    pay_type: String,
    ext_param: Option<String>,
    sign: String,
    timestamp: i64,
    return_url: Option<String>,
}

#[derive(Debug, FromRow)]
struct Merchant {
    id: i64,
    no: String,
    api_public_key: Option<String>,
    notify_url: Option<String>,
    return_url: Option<String>,
    status: i64,
}

#[derive(Debug, FromRow)]
struct QrcodeChoice {
    id: i64,
    shop_id: i64,
    shop_name: String,
    pay_type: String,
    qrcode_url: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CreateOrderResult {
    order_no: String,
    out_trade_no: String,
    amount: Money,
    pay_type: String,
    pay_method: String,
    qrcode_url: Option<String>,
    pay_page_url: Option<String>,
    expire_time: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OrderQuery {
    merchant_no: String,
    out_trade_no: String,
    timestamp: i64,
    sign: String,
}

#[derive(Debug, FromRow)]
struct OrderView {
    order_no: String,
    out_trade_no: String,
    amount_cents: i64,
    pay_amount_cents: Option<i64>,
    subject: String,
    status: i64,
    pay_type: String,
    pay_time: Option<i64>,
    expire_time: i64,
    return_url: Option<String>,
    merchant_no: String,
    merchant_name: String,
    shop_name: Option<String>,
    qrcode_url: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct QueryResult {
    order_no: String,
    out_trade_no: String,
    amount: Money,
    pay_amount: Option<Money>,
    status: i64,
    pay_time: Option<i64>,
    expire_time: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PaymentPageResult {
    merchant_no: String,
    order_no: String,
    out_trade_no: String,
    amount: Money,
    subject: String,
    status: i64,
    pay_type: String,
    expire_time: i64,
    shop_name: String,
    qrcode_url: String,
    return_url: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PaymentStatusResult {
    order_no: String,
    status: i64,
    pay_time: Option<i64>,
    pay_amount: Option<Money>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PaymentResult {
    order_no: String,
    out_trade_no: String,
    amount: Money,
    pay_amount: Option<Money>,
    subject: String,
    status: i64,
    pay_type: String,
    pay_time: Option<i64>,
    merchant_name: String,
    return_url: Option<String>,
}

async fn create_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<CreateOrder>,
) -> Result<Json<ApiResponse<CreateOrderResult>>, AppError> {
    let client_ip = client_ip(&headers);
    let result = insert_order(&state, request, "api", &client_ip).await?;
    Ok(Json(ApiResponse::success(result)))
}

async fn submit_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(request): Form<CreateOrder>,
) -> impl IntoResponse {
    let client_ip = client_ip(&headers);
    match insert_order(&state, request, "page", &client_ip).await {
        Ok(result) => Redirect::to(
            result
                .pay_page_url
                .as_deref()
                .unwrap_or(&state.config.page_domain),
        )
        .into_response(),
        Err(error) => {
            let message = percent_encode(&error.to_string());
            Redirect::to(&format!(
                "{}/pay/error?message={message}",
                state.config.page_domain
            ))
            .into_response()
        }
    }
}

async fn insert_order(
    state: &AppState,
    request: CreateOrder,
    pay_method: &str,
    client_ip: &str,
) -> Result<CreateOrderResult, AppError> {
    validate_create_request(&request)?;
    let now = Utc::now().timestamp();
    validate_timestamp(request.timestamp, now)?;
    let merchant = fetch_active_merchant(state, &request.merchant_no).await?;
    verify_merchant_signature(
        &signature_params(&request),
        &request.sign,
        merchant.api_public_key.as_deref(),
    )?;

    let qrcode = sqlx::query_as::<_, QrcodeChoice>(
        "SELECT q.id, q.shop_id, s.shop_name, q.pay_type, q.qrcode_url \
         FROM fp_pay_qrcode q \
         JOIN fp_shop s ON s.id = q.shop_id AND s.deleted = 0 AND s.status = 1 \
         WHERE q.merchant_id = ? AND s.shop_no = ? AND q.pay_type = ? \
           AND q.status = 1 AND q.deleted = 0 \
         ORDER BY q.sort_weight DESC, q.total_count ASC, q.create_time DESC LIMIT 1",
    )
    .bind(merchant.id)
    .bind(&request.shop_no)
    .bind(&request.pay_type)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::Business("暂无可用的收款通道，请联系商户".into()))?;

    let order_no = generate_order_no();
    let expire_time = now + state.config.order_timeout_minutes * 60;
    let return_url = non_blank(request.return_url.as_deref()).or(merchant.return_url.as_deref());
    let insert = sqlx::query(
        "INSERT INTO fp_pay_order \
         (order_no, out_trade_no, merchant_id, shop_id, qrcode_id, pay_type, pay_method, \
          amount_cents, subject, status, notify_url, return_url, notify_status, notify_count, \
          expire_time, client_ip, ext_param, create_time, update_time) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?, 0, 0, ?, ?, ?, ?, ?)",
    )
    .bind(&order_no)
    .bind(&request.out_trade_no)
    .bind(merchant.id)
    .bind(qrcode.shop_id)
    .bind(qrcode.id)
    .bind(&qrcode.pay_type)
    .bind(pay_method)
    .bind(request.amount.cents())
    .bind(&request.subject)
    .bind(&merchant.notify_url)
    .bind(return_url)
    .bind(expire_time)
    .bind(client_ip)
    .bind(non_blank(request.ext_param.as_deref()))
    .bind(now)
    .bind(now)
    .execute(&state.pool)
    .await;

    if let Err(error) = insert {
        if error
            .as_database_error()
            .is_some_and(sqlx::error::DatabaseError::is_unique_violation)
        {
            return Err(AppError::Business("商户订单号已存在".into()));
        }
        return Err(error.into());
    }

    tracing::info!(%order_no, merchant_no = %merchant.no, shop_name = %qrcode.shop_name, "payment order created");
    Ok(CreateOrderResult {
        order_no: order_no.clone(),
        out_trade_no: request.out_trade_no,
        amount: request.amount,
        pay_type: qrcode.pay_type,
        pay_method: pay_method.to_owned(),
        qrcode_url: (pay_method == "api").then_some(qrcode.qrcode_url).flatten(),
        pay_page_url: (pay_method == "page")
            .then(|| format!("{}/pay/{order_no}", state.config.page_domain)),
        expire_time,
    })
}

async fn query_order(
    State(state): State<AppState>,
    Query(query): Query<OrderQuery>,
) -> Result<Json<ApiResponse<QueryResult>>, AppError> {
    validate_required_query(&query)?;
    validate_timestamp(query.timestamp, Utc::now().timestamp())?;
    let merchant = fetch_active_merchant(&state, &query.merchant_no).await?;
    verify_merchant_signature(
        &query_signature_params(&query),
        &query.sign,
        merchant.api_public_key.as_deref(),
    )?;
    expire_orders(&state).await?;
    let order = fetch_order_by_external_id(&state, &query.merchant_no, &query.out_trade_no)
        .await?
        .ok_or_else(|| AppError::Business("订单不存在".into()))?;
    Ok(Json(ApiResponse::success(QueryResult::from(order))))
}

async fn fetch_active_merchant(state: &AppState, merchant_no: &str) -> Result<Merchant, AppError> {
    let merchant = sqlx::query_as::<_, Merchant>(
        "SELECT id, merchant_no AS no, api_public_key, notify_url, return_url, status \
         FROM fp_merchant WHERE merchant_no = ? AND deleted = 0",
    )
    .bind(merchant_no)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::Business("商户不存在".into()))?;
    if merchant.status != 1 {
        return Err(AppError::Business("商户已被禁用".into()));
    }
    Ok(merchant)
}

fn verify_merchant_signature(
    params: &BTreeMap<String, String>,
    signature: &str,
    public_key: Option<&str>,
) -> Result<(), AppError> {
    let public_key = public_key
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            AppError::Business("商户未配置 Ed25519 公钥，请先在开发配置中轮换 API 密钥".into())
        })?;
    if !verify_sign(params, signature, public_key) {
        return Err(AppError::Business("签名验证失败".into()));
    }
    Ok(())
}

fn validate_timestamp(timestamp: i64, now: i64) -> Result<(), AppError> {
    if now.abs_diff(timestamp) > REQUEST_MAX_AGE_SECONDS.unsigned_abs() {
        return Err(AppError::Business("请求已过期".into()));
    }
    Ok(())
}

fn validate_required_query(query: &OrderQuery) -> Result<(), AppError> {
    for (value, message) in [
        (&query.merchant_no, "商户编号不能为空"),
        (&query.out_trade_no, "商户订单号不能为空"),
        (&query.sign, "签名不能为空"),
    ] {
        if value.trim().is_empty() {
            return Err(AppError::Business(message.into()));
        }
    }
    Ok(())
}

async fn payment_page(
    State(state): State<AppState>,
    Path(order_no): Path<String>,
) -> Result<Json<ApiResponse<PaymentPageResult>>, AppError> {
    expire_orders(&state).await?;
    let order = fetch_order(&state, &order_no)
        .await?
        .ok_or_else(|| AppError::Business("订单不存在".into()))?;
    Ok(Json(ApiResponse::success(PaymentPageResult::from(order))))
}

async fn payment_status(
    State(state): State<AppState>,
    Path(order_no): Path<String>,
) -> Result<Json<ApiResponse<PaymentStatusResult>>, AppError> {
    expire_orders(&state).await?;
    let order = fetch_order(&state, &order_no)
        .await?
        .ok_or_else(|| AppError::Business("订单不存在".into()))?;
    Ok(Json(ApiResponse::success(PaymentStatusResult::from(order))))
}

async fn payment_result(
    State(state): State<AppState>,
    Path(order_no): Path<String>,
) -> Result<Json<ApiResponse<PaymentResult>>, AppError> {
    expire_orders(&state).await?;
    let order = fetch_order(&state, &order_no)
        .await?
        .ok_or_else(|| AppError::Business("订单不存在".into()))?;
    Ok(Json(ApiResponse::success(PaymentResult::from(order))))
}

async fn expire_orders(state: &AppState) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE fp_pay_order SET status = 2, update_time = ? \
         WHERE status = 0 AND expire_time <= ?",
    )
    .bind(Utc::now().timestamp())
    .bind(Utc::now().timestamp())
    .execute(&state.pool)
    .await?;
    Ok(())
}

async fn fetch_order(state: &AppState, order_no: &str) -> Result<Option<OrderView>, AppError> {
    Ok(sqlx::query_as::<_, OrderView>(
        "SELECT o.order_no, o.out_trade_no, o.amount_cents, o.pay_amount_cents, o.subject, \
                o.status, o.pay_type, o.pay_time, o.expire_time, o.return_url, \
                m.merchant_no, m.merchant_name, s.shop_name, q.qrcode_url \
         FROM fp_pay_order o \
         JOIN fp_merchant m ON m.id = o.merchant_id \
         LEFT JOIN fp_shop s ON s.id = o.shop_id \
         LEFT JOIN fp_pay_qrcode q ON q.id = o.qrcode_id \
         WHERE o.order_no = ?",
    )
    .bind(order_no)
    .fetch_optional(&state.pool)
    .await?)
}

async fn fetch_order_by_external_id(
    state: &AppState,
    merchant_no: &str,
    out_trade_no: &str,
) -> Result<Option<OrderView>, AppError> {
    Ok(sqlx::query_as::<_, OrderView>(
        "SELECT o.order_no, o.out_trade_no, o.amount_cents, o.pay_amount_cents, o.subject, \
                o.status, o.pay_type, o.pay_time, o.expire_time, o.return_url, \
                m.merchant_no, m.merchant_name, s.shop_name, q.qrcode_url \
         FROM fp_pay_order o \
         JOIN fp_merchant m ON m.id = o.merchant_id \
         LEFT JOIN fp_shop s ON s.id = o.shop_id \
         LEFT JOIN fp_pay_qrcode q ON q.id = o.qrcode_id \
         WHERE m.merchant_no = ? AND o.out_trade_no = ?",
    )
    .bind(merchant_no)
    .bind(out_trade_no)
    .fetch_optional(&state.pool)
    .await?)
}

fn validate_create_request(request: &CreateOrder) -> Result<(), AppError> {
    for (value, message) in [
        (&request.merchant_no, "商户编号不能为空"),
        (&request.out_trade_no, "商户订单号不能为空"),
        (&request.shop_no, "店铺编号不能为空"),
        (&request.subject, "商品名称不能为空"),
        (&request.pay_type, "支付类型不能为空"),
        (&request.sign, "签名不能为空"),
    ] {
        if value.trim().is_empty() {
            return Err(AppError::Business(message.into()));
        }
    }
    if request.amount.cents() < 1 {
        return Err(AppError::Business("订单金额最小为0.01元".into()));
    }
    if !matches!(request.pay_type.as_str(), "wxpay" | "alipay") {
        return Err(AppError::Business("支付类型不正确".into()));
    }
    Ok(())
}

fn signature_params(request: &CreateOrder) -> BTreeMap<String, String> {
    let mut params = BTreeMap::from([
        ("merchantNo".into(), request.merchant_no.clone()),
        ("outTradeNo".into(), request.out_trade_no.clone()),
        ("shopNo".into(), request.shop_no.clone()),
        ("payType".into(), request.pay_type.clone()),
        ("amount".into(), request.amount.signing_value().to_owned()),
        ("subject".into(), request.subject.clone()),
        ("timestamp".into(), request.timestamp.to_string()),
    ]);
    if let Some(return_url) = non_blank(request.return_url.as_deref()) {
        params.insert("returnUrl".into(), return_url.to_owned());
    }
    if let Some(ext_param) = non_blank(request.ext_param.as_deref()) {
        params.insert("extParam".into(), ext_param.to_owned());
    }
    params
}

fn query_signature_params(query: &OrderQuery) -> BTreeMap<String, String> {
    BTreeMap::from([
        ("merchantNo".into(), query.merchant_no.clone()),
        ("outTradeNo".into(), query.out_trade_no.clone()),
        ("timestamp".into(), query.timestamp.to_string()),
    ])
}

fn generate_order_no() -> String {
    let now = Utc::now().format("%Y%m%d%H%M%S");
    let random = rand::rng().random_range(0..1_000_000);
    format!("FP{now}{random:06}")
}

fn client_ip(headers: &HeaderMap) -> String {
    ["x-forwarded-for", "proxy-client-ip", "wl-proxy-client-ip"]
        .iter()
        .find_map(|name| headers.get(*name))
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map_or_else(|| "unknown".into(), |value| value.trim().to_owned())
}

fn non_blank(value: Option<&str>) -> Option<&str> {
    value.filter(|value| !value.trim().is_empty())
}

fn percent_encode(value: &str) -> String {
    value
        .bytes()
        .flat_map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                vec![char::from(byte)]
            }
            _ => format!("%{byte:02X}").chars().collect(),
        })
        .collect()
}

impl From<OrderView> for QueryResult {
    fn from(order: OrderView) -> Self {
        Self {
            order_no: order.order_no,
            out_trade_no: order.out_trade_no,
            amount: Money::from_cents(order.amount_cents),
            pay_amount: order.pay_amount_cents.map(Money::from_cents),
            status: order.status,
            pay_time: order.pay_time,
            expire_time: order.expire_time,
        }
    }
}

impl From<OrderView> for PaymentPageResult {
    fn from(order: OrderView) -> Self {
        Self {
            merchant_no: order.merchant_no,
            order_no: order.order_no,
            out_trade_no: order.out_trade_no,
            amount: Money::from_cents(order.amount_cents),
            subject: order.subject,
            status: order.status,
            pay_type: order.pay_type,
            expire_time: order.expire_time,
            shop_name: order.shop_name.unwrap_or_else(|| "收款方".into()),
            qrcode_url: order.qrcode_url.unwrap_or_default(),
            return_url: order.return_url,
        }
    }
}

impl From<OrderView> for PaymentStatusResult {
    fn from(order: OrderView) -> Self {
        Self {
            order_no: order.order_no,
            status: order.status,
            pay_time: order.pay_time,
            pay_amount: order.pay_amount_cents.map(Money::from_cents),
        }
    }
}

impl From<OrderView> for PaymentResult {
    fn from(order: OrderView) -> Self {
        Self {
            order_no: order.order_no,
            out_trade_no: order.out_trade_no,
            amount: Money::from_cents(order.amount_cents),
            pay_amount: order.pay_amount_cents.map(Money::from_cents),
            subject: order.subject,
            status: order.status,
            pay_type: order.pay_type,
            pay_time: order.pay_time,
            merchant_name: order.merchant_name,
            return_url: order.return_url,
        }
    }
}
