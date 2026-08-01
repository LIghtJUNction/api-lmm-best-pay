use std::collections::BTreeMap;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use fastpay_server::{
    build_app_with_pool,
    config::Config,
    db::connect,
    notify::generate_listener_sign,
    sign::{generate_key_pair, generate_sign},
};
use http_body_util::BodyExt;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::Value;
use sqlx::SqlitePool;
use tempfile::TempDir;
use tower::ServiceExt;

struct TestKeys {
    merchant_private_key: String,
    listener_private_key: String,
}

async fn test_app() -> (axum::Router, SqlitePool, TempDir, TestKeys) {
    let directory = tempfile::tempdir().unwrap_or_else(|error| {
        panic!("temporary directory should be created: {error}");
    });
    let database_url = format!("sqlite://{}/fastpay.db", directory.path().display());
    let pool = connect(&database_url).await.unwrap_or_else(|error| {
        panic!("test database should open: {error}");
    });
    let config = Config::new(
        "127.0.0.1:0".into(),
        database_url,
        "https://pay.example.test",
        10,
    )
    .unwrap_or_else(|error| panic!("test configuration should be valid: {error}"));
    let app = build_app_with_pool(config, pool.clone())
        .await
        .unwrap_or_else(|error| panic!("test router should build: {error}"));

    let signing_keys = generate_key_pair();
    let listener_keys = generate_key_pair();
    sqlx::query(
        "INSERT INTO fp_merchant \
         (id, merchant_no, merchant_name, username, password, api_key, api_secret, \
          api_public_key, listener_public_key, status) VALUES \
         (1, 'M10001', '测试商户', 'merchant', 'hash', 'key', 'secret', ?, ?, 1)",
    )
    .bind(signing_keys.public_key)
    .bind(listener_keys.public_key)
    .execute(&pool)
    .await
    .unwrap_or_else(|error| panic!("merchant fixture should insert: {error}"));
    sqlx::query(
        "INSERT INTO fp_shop (id, merchant_id, shop_no, shop_name, status) VALUES \
         (1, 1, 'S10001', '测试店铺一', 1), \
         (2, 1, 'S10002', '测试店铺二', 1)",
    )
    .execute(&pool)
    .await
    .unwrap_or_else(|error| panic!("shop fixture should insert: {error}"));
    sqlx::query(
        "INSERT INTO fp_merchant_channel \
         (id, channel_name, merchant_id, pay_type, status) VALUES \
         (1, '支付宝监听一', 1, 'alipay', 1), \
         (2, '支付宝监听二', 1, 'alipay', 1), \
         (3, '微信监听', 1, 'wxpay', 1)",
    )
    .execute(&pool)
    .await
    .unwrap_or_else(|error| panic!("channel fixture should insert: {error}"));
    sqlx::query(
        "INSERT INTO fp_pay_qrcode \
         (id, merchant_id, channel_id, shop_id, pay_type, qrcode_url, status, sort_weight) VALUES \
         (1, 1, 1, 1, 'alipay', 'https://qr.example.test/alipay-one', 1, 10), \
         (2, 1, 2, 2, 'alipay', 'https://qr.example.test/alipay-two', 1, 10), \
         (3, 1, 3, 1, 'wxpay', 'https://qr.example.test/wxpay', 1, 10)",
    )
    .execute(&pool)
    .await
    .unwrap_or_else(|error| panic!("QR fixture should insert: {error}"));

    (
        app,
        pool,
        directory,
        TestKeys {
            merchant_private_key: signing_keys.private_key,
            listener_private_key: listener_keys.private_key,
        },
    )
}

fn sign_request(params: &BTreeMap<String, String>, private_key: &str) -> String {
    generate_sign(params, private_key)
        .unwrap_or_else(|error| panic!("test request should sign: {error}"))
}

async fn create_signed_order(
    app: &axum::Router,
    private_key: &str,
    out_trade_no: &str,
    shop_no: &str,
    pay_type: &str,
    amount: &str,
) -> Value {
    let timestamp = chrono::Utc::now().timestamp();
    let params = BTreeMap::from([
        ("merchantNo".into(), "M10001".into()),
        ("outTradeNo".into(), out_trade_no.into()),
        ("shopNo".into(), shop_no.into()),
        ("payType".into(), pay_type.into()),
        ("amount".into(), amount.into()),
        ("subject".into(), "支付闭环测试".into()),
        ("timestamp".into(), timestamp.to_string()),
    ]);
    let body = serde_json::json!({
        "merchantNo": "M10001",
        "outTradeNo": out_trade_no,
        "shopNo": shop_no,
        "payType": pay_type,
        "amount": amount,
        "subject": "支付闭环测试",
        "timestamp": timestamp,
        "sign": sign_request(&params, private_key)
    });
    let response = app
        .clone()
        .oneshot(
            Request::post("/api/pay/create")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap_or_else(|error| panic!("create request should build: {error}")),
        )
        .await
        .unwrap_or_else(|error| panic!("create request should complete: {error}"));
    let status = response.status();
    let body = response
        .into_body()
        .collect()
        .await
        .unwrap_or_else(|error| panic!("create response should read: {error}"))
        .to_bytes();
    let json: Value = serde_json::from_slice(&body)
        .unwrap_or_else(|error| panic!("create response should be JSON: {error}"));

    assert_eq!(status, StatusCode::OK, "unexpected create response: {json}");
    json
}

async fn send_listener_notification(
    app: &axum::Router,
    listener_private_key: &str,
    channel_id: impl Into<Value>,
    package_name: &str,
    title: &str,
    message: &str,
    receive_time: &str,
) -> Value {
    let timestamp = chrono::Utc::now().timestamp_millis().to_string();
    let channel_id = channel_id.into();
    let channel_id_for_signing = channel_id
        .as_i64()
        .map(|value| value.to_string())
        .or_else(|| channel_id.as_str().map(str::to_owned))
        .unwrap_or_default();
    let signing_params = BTreeMap::from([
        ("channelId".into(), channel_id_for_signing),
        ("packageName".into(), package_name.into()),
        ("title".into(), title.into()),
        ("msg".into(), message.into()),
        ("receiveTime".into(), receive_time.into()),
        ("timestamp".into(), timestamp.clone()),
        ("signatureAlgorithm".into(), "Ed25519".into()),
    ]);
    let body = serde_json::json!({
        "channelId": channel_id,
        "packageName": package_name,
        "title": title,
        "msg": message,
        "receiveTime": receive_time,
        "timestamp": timestamp,
        "signatureAlgorithm": "Ed25519",
        "sign": generate_listener_sign(&signing_params, listener_private_key)
            .unwrap_or_else(|error| panic!("listener notification should sign: {error}"))
    });
    let response = app
        .clone()
        .oneshot(
            Request::post("/api/notify/callback")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap_or_else(|error| panic!("notify request should build: {error}")),
        )
        .await
        .unwrap_or_else(|error| panic!("notify request should complete: {error}"));
    let status = response.status();
    let body = response
        .into_body()
        .collect()
        .await
        .unwrap_or_else(|error| panic!("notify response should read: {error}"))
        .to_bytes();
    let json: Value = serde_json::from_slice(&body)
        .unwrap_or_else(|error| panic!("notify response should be JSON: {error}"));

    assert_eq!(status, StatusCode::OK, "unexpected notify response: {json}");
    json
}

#[tokio::test]
async fn service_info_should_report_the_rust_sqlite_runtime() {
    let (app, _pool, _directory, _private_key) = test_app().await;
    let response = app
        .oneshot(
            Request::get("/fastpay-server/api/info")
                .body(Body::empty())
                .unwrap_or_else(|error| panic!("request should build: {error}")),
        )
        .await
        .unwrap_or_else(|error| panic!("request should complete: {error}"));
    assert_eq!(response.status(), StatusCode::OK);

    let body = response
        .into_body()
        .collect()
        .await
        .unwrap_or_else(|error| panic!("response should read: {error}"))
        .to_bytes();
    let json: Value = serde_json::from_slice(&body)
        .unwrap_or_else(|error| panic!("response should be JSON: {error}"));

    assert_eq!(json["code"], 200);
    assert_eq!(json["data"]["runtime"], "rust");
    assert_eq!(json["data"]["database"], "sqlite");
    assert_eq!(
        json["data"]["endpoints"]["创建支付订单"],
        "POST /api/pay/create"
    );
}

#[tokio::test]
async fn prefixed_service_root_should_report_the_rust_sqlite_runtime() {
    let (app, _pool, _directory, _private_key) = test_app().await;
    let response = app
        .oneshot(
            Request::get("/fastpay-server/")
                .body(Body::empty())
                .unwrap_or_else(|error| panic!("request should build: {error}")),
        )
        .await
        .unwrap_or_else(|error| panic!("request should complete: {error}"));
    let status = response.status();
    let body = response
        .into_body()
        .collect()
        .await
        .unwrap_or_else(|error| panic!("response should read: {error}"))
        .to_bytes();
    let json: Value = serde_json::from_slice(&body)
        .unwrap_or_else(|error| panic!("response should be JSON: {error}"));

    assert_eq!(
        (status, &json["runtime"], &json["database"]),
        (
            StatusCode::OK,
            &Value::String("rust".into()),
            &Value::String("sqlite".into())
        )
    );
}

#[tokio::test]
async fn create_order_should_return_at_least_ten_minutes_of_ttl() {
    let (app, _pool, _directory, keys) = test_app().await;
    let timestamp = chrono::Utc::now().timestamp();
    let params = BTreeMap::from([
        ("merchantNo".into(), "M10001".into()),
        ("outTradeNo".into(), "ORDER-1".into()),
        ("shopNo".into(), "S10001".into()),
        ("payType".into(), "alipay".into()),
        ("amount".into(), "0.01".into()),
        ("subject".into(), "测试订单".into()),
        ("timestamp".into(), timestamp.to_string()),
    ]);
    let sign = sign_request(&params, &keys.merchant_private_key);
    let request_body = serde_json::json!({
        "merchantNo": "M10001",
        "outTradeNo": "ORDER-1",
        "shopNo": "S10001",
        "payType": "alipay",
        "amount": "0.01",
        "subject": "测试订单",
        "timestamp": timestamp,
        "sign": sign
    });
    let body = serde_json::to_vec(&request_body)
        .unwrap_or_else(|error| panic!("request should serialize: {error}"));

    let response = app
        .oneshot(
            Request::post("/fastpay-server/api/pay/create")
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap_or_else(|error| panic!("request should build: {error}")),
        )
        .await
        .unwrap_or_else(|error| panic!("request should complete: {error}"));
    assert_eq!(response.status(), StatusCode::OK);
    let body = response
        .into_body()
        .collect()
        .await
        .unwrap_or_else(|error| panic!("response should read: {error}"))
        .to_bytes();
    let json: Value = serde_json::from_slice(&body)
        .unwrap_or_else(|error| panic!("response should be JSON: {error}"));
    let expiry = json["data"]["expireTime"]
        .as_i64()
        .unwrap_or_else(|| panic!("expireTime should be an integer"));

    assert!(expiry - timestamp >= 600);
}

#[tokio::test]
async fn create_order_should_reject_invalid_signature_without_writing_order() {
    let (app, pool, _directory, _private_key) = test_app().await;
    let body = serde_json::json!({
        "merchantNo": "M10001",
        "outTradeNo": "ORDER-BAD-SIGN",
        "shopNo": "S10001",
        "payType": "alipay",
        "amount": "0.01",
        "subject": "测试订单",
        "timestamp": chrono::Utc::now().timestamp(),
        "sign": "invalid"
    });

    let response = app
        .oneshot(
            Request::post("/api/pay/create")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap_or_else(|error| panic!("request should build: {error}")),
        )
        .await
        .unwrap_or_else(|error| panic!("request should complete: {error}"));
    let body = response
        .into_body()
        .collect()
        .await
        .unwrap_or_else(|error| panic!("response should read: {error}"))
        .to_bytes();
    let json: Value = serde_json::from_slice(&body)
        .unwrap_or_else(|error| panic!("response should be JSON: {error}"));
    let order_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM fp_pay_order WHERE out_trade_no = 'ORDER-BAD-SIGN'",
    )
    .fetch_one(&pool)
    .await
    .unwrap_or_else(|error| panic!("order count should read: {error}"));

    assert_eq!(
        (json["message"].as_str(), order_count),
        (Some("签名验证失败"), 0)
    );
}

#[tokio::test]
async fn signed_listener_callback_should_atomically_confirm_matching_order() {
    let (app, _pool, _directory, keys) = test_app().await;
    let timestamp = chrono::Utc::now().timestamp();
    let params = BTreeMap::from([
        ("merchantNo".into(), "M10001".into()),
        ("outTradeNo".into(), "ORDER-NOTIFY".into()),
        ("shopNo".into(), "S10001".into()),
        ("payType".into(), "alipay".into()),
        ("amount".into(), "8.88".into()),
        ("subject".into(), "回调测试".into()),
        ("timestamp".into(), timestamp.to_string()),
    ]);
    let create_body = serde_json::json!({
        "merchantNo": "M10001",
        "outTradeNo": "ORDER-NOTIFY",
        "shopNo": "S10001",
        "payType": "alipay",
        "amount": "8.88",
        "subject": "回调测试",
        "timestamp": timestamp,
        "sign": sign_request(&params, &keys.merchant_private_key)
    });
    let create_response = app
        .clone()
        .oneshot(
            Request::post("/api/pay/create")
                .header("content-type", "application/json")
                .body(Body::from(create_body.to_string()))
                .unwrap_or_else(|error| panic!("create request should build: {error}")),
        )
        .await
        .unwrap_or_else(|error| panic!("create request should complete: {error}"));
    assert_eq!(create_response.status(), StatusCode::OK);

    send_listener_notification(
        &app,
        &keys.listener_private_key,
        1,
        "com.eg.android.AlipayGphone",
        "你已成功收款8.88元（新顾客消费）",
        "支付宝到账",
        "2026-07-31 12:00:00",
    )
    .await;

    let query_timestamp = chrono::Utc::now().timestamp();
    let query_params = BTreeMap::from([
        ("merchantNo".into(), "M10001".into()),
        ("outTradeNo".into(), "ORDER-NOTIFY".into()),
        ("timestamp".into(), query_timestamp.to_string()),
    ]);
    let query_sign = sign_request(&query_params, &keys.merchant_private_key);
    let query_sign = utf8_percent_encode(&query_sign, NON_ALPHANUMERIC);
    let query_response = app
        .oneshot(
            Request::get(format!(
                "/api/pay/query?merchantNo=M10001&outTradeNo=ORDER-NOTIFY&timestamp={query_timestamp}&sign={query_sign}"
            ))
                .body(Body::empty())
                .unwrap_or_else(|error| panic!("query request should build: {error}")),
        )
        .await
        .unwrap_or_else(|error| panic!("query request should complete: {error}"));
    let query_body = query_response
        .into_body()
        .collect()
        .await
        .unwrap_or_else(|error| panic!("query response should read: {error}"))
        .to_bytes();
    let query_json: Value = serde_json::from_slice(&query_body)
        .unwrap_or_else(|error| panic!("query response should be JSON: {error}"));

    assert_eq!(query_json["data"]["status"], 1);
}

#[tokio::test]
async fn listener_callback_should_only_confirm_an_order_from_its_channel() {
    let (app, pool, _directory, keys) = test_app().await;
    create_signed_order(
        &app,
        &keys.merchant_private_key,
        "ORDER-CHANNEL-ONE",
        "S10001",
        "alipay",
        "7.77",
    )
    .await;
    create_signed_order(
        &app,
        &keys.merchant_private_key,
        "ORDER-CHANNEL-TWO",
        "S10002",
        "alipay",
        "7.77",
    )
    .await;

    send_listener_notification(
        &app,
        &keys.listener_private_key,
        2,
        "com.eg.android.AlipayGphone",
        "你已成功收款7.77元（新顾客消费）",
        "支付宝到账",
        "2026-08-01 10:00:01",
    )
    .await;

    let statuses: Vec<(String, i64)> = sqlx::query_as(
        "SELECT out_trade_no, status FROM fp_pay_order \
         WHERE out_trade_no IN ('ORDER-CHANNEL-ONE', 'ORDER-CHANNEL-TWO') \
         ORDER BY out_trade_no",
    )
    .fetch_all(&pool)
    .await
    .unwrap_or_else(|error| panic!("order statuses should read: {error}"));

    assert_eq!(
        statuses,
        vec![
            ("ORDER-CHANNEL-ONE".into(), 0),
            ("ORDER-CHANNEL-TWO".into(), 1),
        ]
    );
}

#[tokio::test]
async fn repeated_listener_notification_should_not_confirm_a_second_order() {
    let (app, pool, _directory, keys) = test_app().await;
    create_signed_order(
        &app,
        &keys.merchant_private_key,
        "ORDER-REPLAY-ONE",
        "S10001",
        "alipay",
        "9.99",
    )
    .await;
    create_signed_order(
        &app,
        &keys.merchant_private_key,
        "ORDER-REPLAY-TWO",
        "S10001",
        "alipay",
        "9.99",
    )
    .await;

    for _ in 0..2 {
        send_listener_notification(
            &app,
            &keys.listener_private_key,
            1,
            "com.eg.android.AlipayGphone",
            "你已成功收款9.99元（新顾客消费）",
            "支付宝到账",
            "2026-08-01 10:00:02",
        )
        .await;
    }

    let paid_order_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM fp_pay_order \
         WHERE out_trade_no LIKE 'ORDER-REPLAY-%' AND status = 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap_or_else(|error| panic!("paid order count should read: {error}"));

    assert_eq!(paid_order_count, 1);
}

#[tokio::test]
async fn wechat_listener_notification_should_complete_the_payment_flow() {
    let (app, pool, _directory, keys) = test_app().await;
    create_signed_order(
        &app,
        &keys.merchant_private_key,
        "ORDER-WECHAT",
        "S10001",
        "wxpay",
        "6.66",
    )
    .await;

    send_listener_notification(
        &app,
        &keys.listener_private_key,
        3,
        "com.tencent.mm",
        "微信收款助手",
        "微信支付收款6.66元",
        "2026-08-01 10:00:03",
    )
    .await;

    let status: i64 =
        sqlx::query_scalar("SELECT status FROM fp_pay_order WHERE out_trade_no = 'ORDER-WECHAT'")
            .fetch_one(&pool)
            .await
            .unwrap_or_else(|error| panic!("WeChat order status should read: {error}"));

    assert_eq!(status, 1);
}

#[tokio::test]
async fn listener_callback_should_accept_a_legacy_quoted_channel_id() {
    let (app, pool, _directory, keys) = test_app().await;
    create_signed_order(
        &app,
        &keys.merchant_private_key,
        "ORDER-LEGACY-CHANNEL-ID",
        "S10001",
        "alipay",
        "5.55",
    )
    .await;

    send_listener_notification(
        &app,
        &keys.listener_private_key,
        "1",
        "com.eg.android.AlipayGphone",
        "你已成功收款5.55元（新顾客消费）",
        "支付宝到账",
        "2026-08-01 10:00:04",
    )
    .await;

    let status: i64 = sqlx::query_scalar(
        "SELECT status FROM fp_pay_order WHERE out_trade_no = 'ORDER-LEGACY-CHANNEL-ID'",
    )
    .fetch_one(&pool)
    .await
    .unwrap_or_else(|error| panic!("legacy-template order status should read: {error}"));

    assert_eq!(status, 1);
}
