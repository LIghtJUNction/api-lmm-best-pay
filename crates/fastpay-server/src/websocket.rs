//! Payment result `WebSocket` endpoint.

use axum::{
    Router,
    extract::{Path, State, WebSocketUpgrade, ws::Message},
    response::Response,
    routing::get,
};
use futures_util::{SinkExt, StreamExt};

use crate::AppState;

/// Browser payment-listener routes.
pub fn websocket_routes() -> Router<AppState> {
    Router::new().route("/ws/pay/{merchant_no}/{out_trade_no}", get(payment_socket))
}

async fn payment_socket(
    State(state): State<AppState>,
    Path((merchant_no, out_trade_no)): Path<(String, String)>,
    upgrade: WebSocketUpgrade,
) -> Response {
    let valid = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM fp_pay_order o \
         JOIN fp_merchant m ON m.id = o.merchant_id \
         WHERE m.merchant_no = ? AND o.out_trade_no = ? AND m.deleted = 0",
    )
    .bind(&merchant_no)
    .bind(&out_trade_no)
    .fetch_one(&state.pool)
    .await
    .is_ok_and(|count| count > 0);

    upgrade.on_upgrade(move |socket| async move {
        if !valid {
            let (mut sender, _receiver) = socket.split();
            let _send_result = sender
                .send(Message::Close(Some(axum::extract::ws::CloseFrame {
                    code: 1008,
                    reason: "订单不存在".into(),
                })))
                .await;
            return;
        }
        serve_socket(state, socket, out_trade_no).await;
    })
}

async fn serve_socket(state: AppState, socket: axum::extract::ws::WebSocket, out_trade_no: String) {
    let mut events = state.hub.subscribe(&out_trade_no).await;
    let (mut sender, mut receiver) = socket.split();

    loop {
        tokio::select! {
            incoming = receiver.next() => match incoming {
                Some(Ok(Message::Text(text))) if text.as_str() == "ping" => {
                    let heartbeat = serde_json::json!({"type": "HEARTBEAT", "content": "pong"});
                    if sender.send(Message::Text(heartbeat.to_string().into())).await.is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                _ => {}
            },
            event = events.recv() => match event {
                Ok(event) => {
                    let Ok(payload) = serde_json::to_string(&event) else {
                        break;
                    };
                    let _send_result = sender.send(Message::Text(payload.into())).await;
                    let _close_result = sender.send(Message::Close(None)).await;
                    break;
                }
                Err(_) => break,
            }
        }
    }
}
