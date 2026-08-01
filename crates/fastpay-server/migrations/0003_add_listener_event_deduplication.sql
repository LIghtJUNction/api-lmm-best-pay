CREATE TABLE IF NOT EXISTS fp_listener_event (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    channel_id INTEGER NOT NULL REFERENCES fp_merchant_channel(id) ON DELETE RESTRICT,
    fingerprint TEXT NOT NULL,
    order_no TEXT REFERENCES fp_pay_order(order_no) ON DELETE SET NULL,
    receive_time TEXT NOT NULL,
    create_time INTEGER NOT NULL DEFAULT (unixepoch()),
    UNIQUE (channel_id, fingerprint)
) STRICT;

CREATE INDEX IF NOT EXISTS idx_listener_event_create_time
    ON fp_listener_event(create_time DESC);
