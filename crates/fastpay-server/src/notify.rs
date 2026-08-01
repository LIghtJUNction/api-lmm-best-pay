//! Signed payment-listener callbacks and atomic order confirmation.

use std::collections::BTreeMap;

use axum::{Json, Router, extract::State, routing::post};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chrono::Utc;
use serde::{Deserialize, Deserializer, de::Error as _};
use sha2::{Digest, Sha256};
use sqlx::{FromRow, Sqlite, Transaction};

use crate::{
    AppState,
    error::AppError,
    hub::PaymentEvent,
    merchant_notify::spawn_delivery,
    money::Money,
    response::ApiResponse,
    sign::{SIGNATURE_ALGORITHM, generate_sign, verify_sign},
};

const LISTENER_TIMESTAMP_TOLERANCE_MILLIS: i64 = 120_000;

/// Signed payment-listener callback routes.
pub fn notify_routes() -> Router<AppState> {
    Router::new().route("/api/notify/callback", post(callback))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PayNotification {
    #[serde(default, deserialize_with = "deserialize_optional_i64")]
    channel_id: Option<i64>,
    #[serde(default)]
    package_name: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    msg: String,
    #[serde(default)]
    receive_time: String,
    timestamp: String,
    signature_algorithm: String,
    sign: String,
}

fn deserialize_optional_i64<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum IntegerOrString {
        Integer(i64),
        String(String),
    }

    match Option::<IntegerOrString>::deserialize(deserializer)? {
        None => Ok(None),
        Some(IntegerOrString::Integer(value)) => Ok(Some(value)),
        Some(IntegerOrString::String(value)) => {
            value.trim().parse().map(Some).map_err(D::Error::custom)
        }
    }
}

#[derive(Debug, FromRow)]
struct ListenerChannel {
    merchant_id: i64,
    pay_type: String,
    channel_status: i64,
    merchant_status: i64,
    listener_public_key: Option<String>,
}

#[derive(Debug, FromRow)]
struct PendingOrder {
    order_no: String,
    out_trade_no: String,
    merchant_id: i64,
    shop_id: Option<i64>,
    qrcode_id: Option<i64>,
    amount_cents: i64,
}

enum Confirmation {
    Confirmed(PendingOrder),
    Duplicate,
    Unmatched,
}

async fn callback(
    State(state): State<AppState>,
    Json(notification): Json<PayNotification>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    let channel_id = notification
        .channel_id
        .ok_or_else(|| AppError::Business("通道ID不能为空".into()))?;
    let channel = sqlx::query_as::<_, ListenerChannel>(
        "SELECT c.merchant_id, c.pay_type, c.status AS channel_status, \
                m.status AS merchant_status, m.listener_public_key \
         FROM fp_merchant_channel c \
         JOIN fp_merchant m ON m.id = c.merchant_id \
         WHERE c.id = ? AND c.deleted = 0 AND m.deleted = 0",
    )
    .bind(channel_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::Business("通道不存在".into()))?;

    if channel.channel_status != 1 {
        return Err(AppError::Business("通道已禁用".into()));
    }
    if channel.merchant_status != 1 {
        return Err(AppError::Business("商户已禁用".into()));
    }
    let public_key = channel
        .listener_public_key
        .as_deref()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::Business("当前商户未配置监听设备公钥".into()))?;
    if !verify_listener_notification(&notification, public_key, Utc::now().timestamp_millis()) {
        return Err(AppError::Business("签名验证失败".into()));
    }

    tracing::debug!(
        channel_id,
        package_name = %notification.package_name,
        receive_time = %notification.receive_time,
        "verified listener callback"
    );
    let amount = parse_notification_amount(&channel.pay_type, &notification)?;
    match confirm_matching_order(&state, channel_id, &channel, amount.cents(), &notification)
        .await?
    {
        Confirmation::Confirmed(order) => {
            state
                .hub
                .publish(
                    &order.out_trade_no,
                    PaymentEvent::Success {
                        out_trade_no: order.out_trade_no.clone(),
                        order_no: order.order_no.clone(),
                        pay_amount: Money::from_cents(order.amount_cents)
                            .signing_value()
                            .to_owned(),
                        message: "支付成功".into(),
                    },
                )
                .await;
            spawn_delivery(state.clone(), order.order_no.clone());
            tracing::info!(order_no = %order.order_no, "payment confirmed by listener callback");
        }
        Confirmation::Duplicate => {
            tracing::info!(channel_id, "ignored duplicate listener callback");
        }
        Confirmation::Unmatched => {
            tracing::warn!(
                channel_id,
                amount_cents = amount.cents(),
                "listener callback matched no pending order"
            );
        }
    }

    Ok(Json(ApiResponse::success(())))
}

async fn confirm_matching_order(
    state: &AppState,
    channel_id: i64,
    channel: &ListenerChannel,
    amount_cents: i64,
    notification: &PayNotification,
) -> Result<Confirmation, AppError> {
    let now = Utc::now().timestamp();
    let fingerprint = listener_fingerprint(notification);
    let mut transaction = state.pool.begin().await?;
    let inserted = sqlx::query(
        "INSERT INTO fp_listener_event \
         (channel_id, fingerprint, receive_time, create_time) VALUES (?, ?, ?, ?) \
         ON CONFLICT(channel_id, fingerprint) DO NOTHING",
    )
    .bind(channel_id)
    .bind(&fingerprint)
    .bind(&notification.receive_time)
    .bind(now)
    .execute(&mut *transaction)
    .await?;
    if inserted.rows_affected() == 0 {
        transaction.rollback().await?;
        return Ok(Confirmation::Duplicate);
    }

    let order = sqlx::query_as::<_, PendingOrder>(
        "SELECT o.order_no, o.out_trade_no, o.merchant_id, o.shop_id, o.qrcode_id, \
                o.amount_cents \
         FROM fp_pay_order o \
         JOIN fp_pay_qrcode q ON q.id = o.qrcode_id AND q.deleted = 0 \
         WHERE o.merchant_id = ? AND o.pay_type = ? AND o.amount_cents = ? \
           AND q.channel_id = ? AND o.status = 0 AND o.expire_time > ? \
         ORDER BY o.create_time ASC, o.id ASC LIMIT 1",
    )
    .bind(channel.merchant_id)
    .bind(&channel.pay_type)
    .bind(amount_cents)
    .bind(channel_id)
    .bind(now)
    .fetch_optional(&mut *transaction)
    .await?;
    let Some(order) = order else {
        transaction.commit().await?;
        return Ok(Confirmation::Unmatched);
    };

    let updated = sqlx::query(
        "UPDATE fp_pay_order SET status = 1, pay_amount_cents = amount_cents, \
         pay_time = ?, update_time = ? WHERE order_no = ? AND status = 0",
    )
    .bind(now)
    .bind(now)
    .bind(&order.order_no)
    .execute(&mut *transaction)
    .await?;
    if updated.rows_affected() == 0 {
        transaction.commit().await?;
        return Ok(Confirmation::Unmatched);
    }

    increment_totals(&mut transaction, &order, now).await?;
    sqlx::query(
        "UPDATE fp_listener_event SET order_no = ? \
         WHERE channel_id = ? AND fingerprint = ?",
    )
    .bind(&order.order_no)
    .bind(channel_id)
    .bind(fingerprint)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(Confirmation::Confirmed(order))
}

fn listener_fingerprint(notification: &PayNotification) -> String {
    let mut digest = Sha256::new();
    for field in [
        &notification.package_name,
        &notification.title,
        &notification.msg,
        &notification.receive_time,
    ] {
        digest.update(field.len().to_be_bytes());
        digest.update(field.as_bytes());
    }
    STANDARD.encode(digest.finalize())
}

async fn increment_totals(
    transaction: &mut Transaction<'_, Sqlite>,
    order: &PendingOrder,
    now: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE fp_merchant SET total_amount_cents = total_amount_cents + ?, \
         total_count = total_count + 1, update_time = ? WHERE id = ?",
    )
    .bind(order.amount_cents)
    .bind(now)
    .bind(order.merchant_id)
    .execute(&mut **transaction)
    .await?;
    if let Some(shop_id) = order.shop_id {
        sqlx::query(
            "UPDATE fp_shop SET total_amount_cents = total_amount_cents + ?, \
             total_count = total_count + 1, update_time = ? WHERE id = ?",
        )
        .bind(order.amount_cents)
        .bind(now)
        .bind(shop_id)
        .execute(&mut **transaction)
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
        .execute(&mut **transaction)
        .await?;
    }
    Ok(())
}

fn parse_notification_amount(
    pay_type: &str,
    notification: &PayNotification,
) -> Result<Money, AppError> {
    let (source, prefix) = match pay_type {
        "wxpay" => (&notification.msg, "微信支付收款"),
        "alipay" => (&notification.title, "你已成功收款"),
        _ => return Err(AppError::Business("未知的支付类型".into())),
    };
    let amount = source
        .split_once(prefix)
        .and_then(|(_, suffix)| suffix.split_once('元').map(|(value, _)| value))
        .ok_or_else(|| AppError::Business("无法解析收款金额".into()))?;
    amount
        .parse::<Money>()
        .map_err(|message| AppError::Business(message.into()))
}

fn verify_listener_notification(
    notification: &PayNotification,
    public_key: &str,
    now_millis: i64,
) -> bool {
    let Ok(timestamp_millis) = notification.timestamp.parse::<i64>() else {
        return false;
    };
    if now_millis.abs_diff(timestamp_millis) > LISTENER_TIMESTAMP_TOLERANCE_MILLIS.unsigned_abs() {
        return false;
    }
    if notification.signature_algorithm != SIGNATURE_ALGORITHM {
        return false;
    }
    verify_sign(
        &listener_signing_params(notification),
        &notification.sign,
        public_key,
    )
}

fn listener_signing_params(notification: &PayNotification) -> BTreeMap<String, String> {
    BTreeMap::from([
        (
            "channelId".into(),
            notification
                .channel_id
                .map_or_else(String::new, |value| value.to_string()),
        ),
        ("packageName".into(), notification.package_name.clone()),
        ("title".into(), notification.title.clone()),
        ("msg".into(), notification.msg.clone()),
        ("receiveTime".into(), notification.receive_time.clone()),
        ("timestamp".into(), notification.timestamp.clone()),
        (
            "signatureAlgorithm".into(),
            notification.signature_algorithm.clone(),
        ),
    ])
}

/// Builds an Ed25519 listener signature for integration tests and clients.
///
/// # Errors
///
/// Returns an error when the private key is not a valid Base64 Ed25519 seed.
pub fn generate_listener_sign(
    params: &BTreeMap<String, String>,
    private_key: &str,
) -> Result<String, crate::sign::MerchantSignatureError> {
    generate_sign(params, private_key)
}

#[cfg(test)]
mod tests {
    use crate::sign::{SIGNATURE_ALGORITHM, generate_key_pair};

    use super::{
        PayNotification, generate_listener_sign, listener_signing_params,
        verify_listener_notification,
    };

    fn notification(timestamp: &str) -> PayNotification {
        PayNotification {
            channel_id: Some(1),
            package_name: "com.tencent.mm".into(),
            title: "微信支付".into(),
            msg: "微信支付收款0.01元".into(),
            receive_time: "2026-08-01 12:00:00".into(),
            timestamp: timestamp.into(),
            signature_algorithm: SIGNATURE_ALGORITHM.into(),
            sign: String::new(),
        }
    }

    #[test]
    fn listener_signature_should_round_trip() {
        let timestamp = "1700000000000";
        let key_pair = generate_key_pair();
        let mut notification = notification(timestamp);
        notification.sign = generate_listener_sign(
            &listener_signing_params(&notification),
            &key_pair.private_key,
        )
        .unwrap_or_else(|error| panic!("generated key should sign: {error}"));

        assert!(verify_listener_notification(
            &notification,
            &key_pair.public_key,
            1_700_000_000_000
        ));
    }

    #[test]
    fn listener_signature_should_reject_stale_timestamp() {
        let timestamp = "1700000000000";
        let key_pair = generate_key_pair();
        let mut notification = notification(timestamp);
        notification.sign = generate_listener_sign(
            &listener_signing_params(&notification),
            &key_pair.private_key,
        )
        .unwrap_or_else(|error| panic!("generated key should sign: {error}"));

        assert!(!verify_listener_notification(
            &notification,
            &key_pair.public_key,
            1_700_000_120_001
        ));
    }

    #[test]
    fn listener_signature_should_reject_tampered_message() {
        let key_pair = generate_key_pair();
        let mut notification = notification("1700000000000");
        notification.sign = generate_listener_sign(
            &listener_signing_params(&notification),
            &key_pair.private_key,
        )
        .unwrap_or_else(|error| panic!("generated key should sign: {error}"));
        notification.msg = "微信支付收款100.00元".into();

        assert!(!verify_listener_notification(
            &notification,
            &key_pair.public_key,
            1_700_000_000_000
        ));
    }
}
