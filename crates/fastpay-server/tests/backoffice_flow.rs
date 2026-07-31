use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use fastpay_server::{
    build_app_with_pool, config::Config, db::connect, sign::public_key_from_private,
};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::SqlitePool;
use tempfile::TempDir;
use tower::ServiceExt;

async fn test_app() -> (Router, SqlitePool, TempDir) {
    let directory = tempfile::tempdir()
        .unwrap_or_else(|error| panic!("temporary directory should be created: {error}"));
    let database_url = format!("sqlite://{}/fastpay.db", directory.path().display());
    let pool = connect(&database_url)
        .await
        .unwrap_or_else(|error| panic!("test database should open: {error}"));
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
    (app, pool, directory)
}

async fn json_request(
    app: Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Value,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let response = app
        .oneshot(
            builder
                .body(Body::from(body.to_string()))
                .unwrap_or_else(|error| panic!("request should build: {error}")),
        )
        .await
        .unwrap_or_else(|error| panic!("request should complete: {error}"));
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .unwrap_or_else(|error| panic!("response should read: {error}"))
        .to_bytes();
    let json = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
    (status, json)
}

async fn login(app: Router, path: &str, username: &str, password: &str) -> String {
    let (status, json) = json_request(
        app,
        "POST",
        path,
        None,
        serde_json::json!({"username": username, "password": password}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    json["data"]["token"]
        .as_str()
        .unwrap_or_else(|| panic!("login should return a token: {json}"))
        .to_owned()
}

#[tokio::test]
async fn default_admin_should_log_in_and_access_dashboard() {
    let (app, _pool, _directory) = test_app().await;
    let token = login(
        app.clone(),
        "/fastpay-server/api/admin/login",
        "admin",
        "test-password",
    )
    .await;

    let (_status, json) = json_request(
        app,
        "GET",
        "/fastpay-server/api/admin/dashboard",
        Some(&token),
        Value::Null,
    )
    .await;

    assert_eq!(json["code"], 200);
}

#[tokio::test]
async fn admin_merchant_page_should_accept_legacy_query_parameters() {
    let (app, _pool, _directory) = test_app().await;
    let token = login(app.clone(), "/api/admin/login", "admin", "test-password").await;

    let (status, json) = json_request(
        app,
        "GET",
        "/api/admin/merchant/page?current=1&size=10",
        Some(&token),
        Value::Null,
    )
    .await;

    assert_eq!(status, StatusCode::OK, "unexpected response: {json}");
}

#[tokio::test]
async fn merchant_token_should_be_forbidden_from_admin_routes() {
    let (app, pool, _directory) = test_app().await;
    sqlx::query(
        "INSERT INTO fp_merchant \
         (merchant_no, merchant_name, username, password, api_key, api_secret, status) \
         VALUES ('M1', '商户一', 'merchant', '5ebe2294ecd0e0f08eab7690d2a6ee69', 'key', 'secret', 1)",
    )
    .execute(&pool)
    .await
    .unwrap_or_else(|error| panic!("merchant fixture should insert: {error}"));
    let token = login(app.clone(), "/api/merchant/login", "merchant", "secret").await;

    let (_status, json) = json_request(
        app,
        "GET",
        "/api/admin/merchant/list",
        Some(&token),
        Value::Null,
    )
    .await;

    assert_eq!(json["code"], 403);
}

#[tokio::test]
async fn legacy_merchant_password_should_upgrade_to_bcrypt_after_login() {
    let (app, pool, _directory) = test_app().await;
    sqlx::query(
        "INSERT INTO fp_merchant \
         (merchant_no, merchant_name, username, password, api_key, api_secret, status) \
         VALUES ('M1', '商户一', 'merchant', '5ebe2294ecd0e0f08eab7690d2a6ee69', 'key', 'secret', 1)",
    )
    .execute(&pool)
    .await
    .unwrap_or_else(|error| panic!("merchant fixture should insert: {error}"));

    let _token = login(app, "/api/merchant/login", "merchant", "secret").await;
    let password: String =
        sqlx::query_scalar("SELECT password FROM fp_merchant WHERE username = 'merchant'")
            .fetch_one(&pool)
            .await
            .unwrap_or_else(|error| panic!("upgraded hash should read: {error}"));

    assert!(password.starts_with("$2"));
}

#[tokio::test]
async fn merchant_should_not_read_another_merchants_shop() {
    let (app, pool, _directory) = test_app().await;
    sqlx::query(
        "INSERT INTO fp_merchant \
         (id, merchant_no, merchant_name, username, password, api_key, api_secret, status) VALUES \
         (1, 'M1', '商户一', 'merchant1', '5ebe2294ecd0e0f08eab7690d2a6ee69', 'key1', 'secret1', 1), \
         (2, 'M2', '商户二', 'merchant2', '5ebe2294ecd0e0f08eab7690d2a6ee69', 'key2', 'secret2', 1)",
    )
    .execute(&pool)
    .await
    .unwrap_or_else(|error| panic!("merchant fixtures should insert: {error}"));
    sqlx::query(
        "INSERT INTO fp_shop (id, merchant_id, shop_no, shop_name, status) \
         VALUES (2, 2, 'S2', '商户二店铺', 1)",
    )
    .execute(&pool)
    .await
    .unwrap_or_else(|error| panic!("shop fixture should insert: {error}"));
    let token = login(app.clone(), "/api/merchant/login", "merchant1", "secret").await;

    let (_status, json) = json_request(
        app,
        "GET",
        "/api/merchant/shop/2",
        Some(&token),
        Value::Null,
    )
    .await;

    assert_ne!(json["code"], 200);
}

#[tokio::test]
async fn rotated_private_key_should_be_returned_once_and_never_persisted() {
    let (app, pool, _directory) = test_app().await;
    sqlx::query(
        "INSERT INTO fp_merchant \
         (merchant_no, merchant_name, username, password, api_key, api_secret, status) \
         VALUES ('M1', '商户一', 'merchant', '5ebe2294ecd0e0f08eab7690d2a6ee69', \
                 'key', 'listener-secret', 1)",
    )
    .execute(&pool)
    .await
    .unwrap_or_else(|error| panic!("merchant fixture should insert: {error}"));
    let token = login(app.clone(), "/api/merchant/login", "merchant", "secret").await;

    let (_status, rotated) = json_request(
        app.clone(),
        "POST",
        "/api/merchant/reset-key",
        Some(&token),
        Value::Null,
    )
    .await;
    let private_key = rotated["data"]["apiPrivateKey"]
        .as_str()
        .unwrap_or_else(|| panic!("rotation should return private key once: {rotated}"));
    let returned_public_key = rotated["data"]["apiPublicKey"]
        .as_str()
        .unwrap_or_else(|| panic!("rotation should return public key: {rotated}"));
    let derived_public_key = public_key_from_private(private_key)
        .unwrap_or_else(|error| panic!("returned private key should be valid: {error}"));

    let (_status, info) = json_request(
        app.clone(),
        "GET",
        "/api/merchant/info",
        Some(&token),
        Value::Null,
    )
    .await;
    let (_status, notify_config) = json_request(
        app,
        "GET",
        "/api/merchant/notify/config",
        Some(&token),
        Value::Null,
    )
    .await;
    let stored_listener_secret: String =
        sqlx::query_scalar("SELECT api_secret FROM fp_merchant WHERE merchant_no = 'M1'")
            .fetch_one(&pool)
            .await
            .unwrap_or_else(|error| panic!("listener secret should read: {error}"));

    assert_eq!(
        (
            derived_public_key.as_str(),
            returned_public_key,
            info["data"]["apiPrivateKey"].as_str(),
            info["data"]["listenerSecret"].as_str(),
            notify_config["data"]["listenerSecret"].as_str(),
            stored_listener_secret.as_str(),
        ),
        (
            returned_public_key,
            returned_public_key,
            None,
            None,
            Some("listener-secret"),
            "listener-secret"
        )
    );
}
