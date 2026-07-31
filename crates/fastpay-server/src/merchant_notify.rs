//! Merchant callback delivery with bounded exponential retries.

use std::{collections::BTreeMap, time::Duration};

use chrono::{DateTime, Utc};
use sqlx::FromRow;

use crate::{AppState, error::AppError, money::Money, sign::generate_sign};

const CALLBACK_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_NOTIFY_ATTEMPTS: i64 = 5;

#[derive(Debug, FromRow)]
struct CallbackOrder {
    order_no: String,
    out_trade_no: String,
    amount_cents: i64,
    pay_amount_cents: Option<i64>,
    pay_type: String,
    status: i64,
    pay_time: Option<i64>,
    ext_param: Option<String>,
    notify_url: Option<String>,
    merchant_no: String,
}

#[derive(Debug, FromRow)]
struct RetryCandidate {
    order_no: String,
    notify_count: i64,
    last_notify_time: i64,
}

/// Starts the lightweight failed-callback retry loop.
pub fn spawn_retry_worker(state: AppState) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(30));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            if let Err(error) = retry_due_notifications(&state).await {
                tracing::error!(%error, "merchant callback retry scan failed");
            }
        }
    });
}

/// Schedules one callback attempt without delaying the payment request.
pub fn spawn_delivery(state: AppState, order_no: String) {
    tokio::spawn(async move {
        if let Err(error) = deliver(&state, &order_no).await {
            tracing::error!(%error, %order_no, "merchant callback attempt failed");
        }
    });
}

async fn retry_due_notifications(state: &AppState) -> Result<(), AppError> {
    let candidates = sqlx::query_as::<_, RetryCandidate>(
        "SELECT order_no, notify_count, last_notify_time FROM fp_pay_order \
         WHERE status = 1 AND notify_status = 2 AND notify_count < ? \
           AND notify_url IS NOT NULL AND notify_url <> '' AND last_notify_time IS NOT NULL \
         ORDER BY last_notify_time ASC LIMIT 32",
    )
    .bind(MAX_NOTIFY_ATTEMPTS)
    .fetch_all(&state.pool)
    .await?;
    let now = Utc::now().timestamp();

    for candidate in candidates {
        let exponent = candidate.notify_count.saturating_sub(1).min(4);
        let retry_delay = 60_i64.saturating_mul(1_i64 << exponent);
        if now >= candidate.last_notify_time.saturating_add(retry_delay) {
            spawn_delivery(state.clone(), candidate.order_no);
        }
    }
    Ok(())
}

async fn deliver(state: &AppState, order_no: &str) -> Result<(), AppError> {
    let order = sqlx::query_as::<_, CallbackOrder>(
        "SELECT o.order_no, o.out_trade_no, o.amount_cents, o.pay_amount_cents, \
                o.pay_type, o.status, o.pay_time, o.ext_param, o.notify_url, \
                m.merchant_no \
         FROM fp_pay_order o JOIN fp_merchant m ON m.id = o.merchant_id \
         WHERE o.order_no = ?",
    )
    .bind(order_no)
    .fetch_optional(&state.pool)
    .await?;
    let Some(order) = order else {
        return Ok(());
    };
    let Some(notify_url) = order.notify_url.as_deref().filter(|url| !url.is_empty()) else {
        return Ok(());
    };

    let mut params = callback_params(&order);
    let signature = generate_sign(&params, &state.config.platform_private_key)
        .map_err(|error| AppError::Configuration(error.to_string()))?;
    params.insert("sign".into(), signature);
    let result = reqwest::Client::builder()
        .timeout(CALLBACK_TIMEOUT)
        .build()
        .map_err(|error| AppError::Business(format!("创建回调客户端失败: {error}")))?
        .post(notify_url)
        .form(&params)
        .send()
        .await;
    let success = match result {
        Ok(response) => response
            .text()
            .await
            .is_ok_and(|body| body.trim().eq_ignore_ascii_case("success")),
        Err(error) => {
            tracing::warn!(%error, %order_no, "merchant callback HTTP request failed");
            false
        }
    };

    let now = Utc::now().timestamp();
    sqlx::query(
        "UPDATE fp_pay_order SET notify_status = ?, notify_count = notify_count + 1, \
         last_notify_time = ?, update_time = ? WHERE order_no = ?",
    )
    .bind(if success { 1 } else { 2 })
    .bind(now)
    .bind(now)
    .bind(order_no)
    .execute(&state.pool)
    .await?;
    Ok(())
}

fn callback_params(order: &CallbackOrder) -> BTreeMap<String, String> {
    let pay_time = order
        .pay_time
        .and_then(|seconds| DateTime::<Utc>::from_timestamp(seconds, 0))
        .map_or_else(String::new, |time| {
            time.format("%Y-%m-%dT%H:%M:%S").to_string()
        });
    let mut params = BTreeMap::from([
        ("merchantNo".into(), order.merchant_no.clone()),
        ("orderNo".into(), order.order_no.clone()),
        ("outTradeNo".into(), order.out_trade_no.clone()),
        (
            "amount".into(),
            Money::from_cents(order.amount_cents)
                .signing_value()
                .to_owned(),
        ),
        (
            "payAmount".into(),
            order
                .pay_amount_cents
                .map(Money::from_cents)
                .map_or_else(String::new, |money| money.signing_value().to_owned()),
        ),
        ("payType".into(), order.pay_type.clone()),
        ("status".into(), order.status.to_string()),
        ("signType".into(), "Ed25519".into()),
        ("payTime".into(), pay_time),
        ("timestamp".into(), Utc::now().timestamp().to_string()),
    ]);
    if let Some(ext_param) = order.ext_param.as_deref().filter(|value| !value.is_empty()) {
        params.insert("extParam".into(), ext_param.to_owned());
    }
    params
}
