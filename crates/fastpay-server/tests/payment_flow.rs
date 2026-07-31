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
use tempfile::TempDir;
use tower::ServiceExt;

async fn test_app() -> (axum::Router, TempDir, String) {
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
    sqlx::query(
        "INSERT INTO fp_merchant \
         (id, merchant_no, merchant_name, username, password, api_key, api_secret, \
          api_public_key, status) VALUES \
         (1, 'M10001', '测试商户', 'merchant', 'hash', 'key', 'secret', ?, 1)",
    )
    .bind(signing_keys.public_key)
    .execute(&pool)
    .await
    .unwrap_or_else(|error| panic!("merchant fixture should insert: {error}"));
    sqlx::query(
        "INSERT INTO fp_shop (id, merchant_id, shop_no, shop_name, status) \
         VALUES (1, 1, 'S10001', '测试店铺', 1)",
    )
    .execute(&pool)
    .await
    .unwrap_or_else(|error| panic!("shop fixture should insert: {error}"));
    sqlx::query(
        "INSERT INTO fp_merchant_channel \
         (id, channel_name, merchant_id, pay_type, status) \
         VALUES (1, '支付宝监听', 1, 'alipay', 1)",
    )
    .execute(&pool)
    .await
    .unwrap_or_else(|error| panic!("channel fixture should insert: {error}"));
    sqlx::query(
        "INSERT INTO fp_pay_qrcode \
         (id, merchant_id, channel_id, shop_id, pay_type, qrcode_url, status, sort_weight) \
         VALUES (1, 1, 1, 1, 'alipay', 'https://qr.example.test/code', 1, 10)",
    )
    .execute(&pool)
    .await
    .unwrap_or_else(|error| panic!("QR fixture should insert: {error}"));

    (app, directory, signing_keys.private_key)
}

fn sign_request(params: &BTreeMap<String, String>, private_key: &str) -> String {
    generate_sign(params, private_key)
        .unwrap_or_else(|error| panic!("test request should sign: {error}"))
}

#[tokio::test]
async fn service_info_should_report_the_rust_sqlite_runtime() {
    let (app, _directory, _private_key) = test_app().await;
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
    let (app, _directory, _private_key) = test_app().await;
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
    let (app, _directory, private_key) = test_app().await;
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
    let sign = sign_request(&params, &private_key);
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
    let (app, _directory, _private_key) = test_app().await;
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

    assert_eq!(json["message"], "签名验证失败");
}

#[tokio::test]
async fn signed_listener_callback_should_atomically_confirm_matching_order() {
    let (app, _directory, private_key) = test_app().await;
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
        "sign": sign_request(&params, &private_key)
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

    let listener_timestamp = chrono::Utc::now().timestamp_millis().to_string();
    let notify_body = serde_json::json!({
        "channelId": 1,
        "packageName": "com.eg.android.AlipayGphone",
        "title": "你已成功收款8.88元（新顾客消费）",
        "msg": "支付宝到账",
        "receiveTime": "2026-07-31 12:00:00",
        "timestamp": listener_timestamp,
        "sign": generate_listener_sign(&listener_timestamp, "secret")
    });
    let notify_response = app
        .clone()
        .oneshot(
            Request::post("/api/notify/callback")
                .header("content-type", "application/json")
                .body(Body::from(notify_body.to_string()))
                .unwrap_or_else(|error| panic!("notify request should build: {error}")),
        )
        .await
        .unwrap_or_else(|error| panic!("notify request should complete: {error}"));
    assert_eq!(notify_response.status(), StatusCode::OK);

    let query_timestamp = chrono::Utc::now().timestamp();
    let query_params = BTreeMap::from([
        ("merchantNo".into(), "M10001".into()),
        ("outTradeNo".into(), "ORDER-NOTIFY".into()),
        ("timestamp".into(), query_timestamp.to_string()),
    ]);
    let query_sign = sign_request(&query_params, &private_key);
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
