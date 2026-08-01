use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use fastpay_server::{build_app_with_pool, config::Config, db::connect, sign::generate_key_pair};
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
async fn merchant_should_register_api_and_listener_public_keys_without_uploading_private_keys() {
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
    let local_key_pair = generate_key_pair();
    let listener_key_pair = generate_key_pair();

    let (_status, updated) = json_request(
        app.clone(),
        "PUT",
        "/api/merchant/public-key",
        Some(&token),
        serde_json::json!({"publicKey": local_key_pair.public_key}),
    )
    .await;
    let returned_public_key = updated["data"]["apiPublicKey"]
        .as_str()
        .unwrap_or_else(|| panic!("registration should return public key: {updated}"));
    let (_status, listener_updated) = json_request(
        app.clone(),
        "PUT",
        "/api/merchant/notify/public-key",
        Some(&token),
        serde_json::json!({"publicKey": listener_key_pair.public_key}),
    )
    .await;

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
    let stored_listener_public_key: Option<String> =
        sqlx::query_scalar("SELECT listener_public_key FROM fp_merchant WHERE merchant_no = 'M1'")
            .fetch_one(&pool)
            .await
            .unwrap_or_else(|error| panic!("listener public key should read: {error}"));
    let stored_api_key: String =
        sqlx::query_scalar("SELECT api_key FROM fp_merchant WHERE merchant_no = 'M1'")
            .fetch_one(&pool)
            .await
            .unwrap_or_else(|error| panic!("API key should read: {error}"));

    assert_eq!(
        (
            returned_public_key,
            listener_updated["code"].as_i64(),
            info["data"]["apiPrivateKey"].as_str(),
            info["data"]["listenerSecret"].as_str(),
            notify_config["data"]["listenerSecret"].as_str(),
            notify_config["data"]["listenerPublicKey"].as_str(),
            notify_config["data"]["signatureAlgorithm"].as_str(),
            stored_listener_public_key.as_deref(),
            stored_api_key.as_str(),
        ),
        (
            local_key_pair.public_key.as_str(),
            Some(200),
            None,
            None,
            None,
            Some(listener_key_pair.public_key.as_str()),
            Some("Ed25519"),
            Some(listener_key_pair.public_key.as_str()),
            "key",
        )
    );
}

#[tokio::test]
async fn merchant_public_key_registration_should_reject_invalid_key_material() {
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

    let (_status, response) = json_request(
        app,
        "PUT",
        "/api/merchant/public-key",
        Some(&token),
        serde_json::json!({"publicKey": "not-a-public-key"}),
    )
    .await;
    let stored_public_key: Option<String> =
        sqlx::query_scalar("SELECT api_public_key FROM fp_merchant WHERE merchant_no = 'M1'")
            .fetch_one(&pool)
            .await
            .unwrap_or_else(|error| panic!("public key should read: {error}"));

    assert_eq!(
        (response["code"].as_i64(), stored_public_key),
        (Some(500), None)
    );
}
