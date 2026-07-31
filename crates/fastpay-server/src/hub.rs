//! In-process payment event fan-out for `WebSocket` clients.

use std::{collections::HashMap, sync::Arc};

use serde::Serialize;
use tokio::sync::{RwLock, broadcast};

/// A payment result delivered to browser listeners.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum PaymentEvent {
    /// The matching order was paid.
    #[serde(rename = "PAY_SUCCESS")]
    Success {
        /// Merchant-supplied order identifier.
        out_trade_no: String,
        /// Platform order identifier.
        order_no: String,
        /// Decimal amount text.
        pay_amount: String,
        /// Human-readable message.
        message: String,
    },
    /// The order expired before payment.
    #[serde(rename = "PAY_TIMEOUT")]
    Timeout {
        /// Merchant-supplied order identifier.
        out_trade_no: String,
        /// Human-readable message.
        message: String,
    },
}

/// Broadcast registry keyed by merchant order number.
#[derive(Clone, Debug, Default)]
pub struct PaymentHub {
    channels: Arc<RwLock<HashMap<String, broadcast::Sender<PaymentEvent>>>>,
}

impl PaymentHub {
    /// Subscribes to events for one merchant order number.
    pub async fn subscribe(&self, out_trade_no: &str) -> broadcast::Receiver<PaymentEvent> {
        let mut channels = self.channels.write().await;
        channels
            .entry(out_trade_no.to_owned())
            .or_insert_with(|| broadcast::channel(8).0)
            .subscribe()
    }

    /// Publishes a terminal event and releases the registry entry.
    pub async fn publish(&self, out_trade_no: &str, event: PaymentEvent) {
        let sender = self.channels.write().await.remove(out_trade_no);
        if let Some(sender) = sender {
            let _receiver_count = sender.send(event);
        }
    }
}
