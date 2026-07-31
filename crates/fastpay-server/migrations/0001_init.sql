PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS fp_admin (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    username TEXT NOT NULL UNIQUE,
    password TEXT NOT NULL,
    nickname TEXT,
    avatar TEXT,
    status INTEGER NOT NULL DEFAULT 1 CHECK (status IN (0, 1)),
    last_login_time INTEGER,
    last_login_ip TEXT,
    create_time INTEGER NOT NULL DEFAULT (unixepoch()),
    update_time INTEGER NOT NULL DEFAULT (unixepoch()),
    deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
) STRICT;

CREATE TABLE IF NOT EXISTS fp_merchant (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    merchant_no TEXT NOT NULL UNIQUE,
    merchant_name TEXT NOT NULL,
    username TEXT NOT NULL UNIQUE,
    password TEXT NOT NULL,
    contact_name TEXT,
    contact_phone TEXT,
    contact_email TEXT,
    api_key TEXT NOT NULL,
    api_secret TEXT NOT NULL,
    notify_url TEXT,
    return_url TEXT,
    total_amount_cents INTEGER NOT NULL DEFAULT 0 CHECK (total_amount_cents >= 0),
    total_count INTEGER NOT NULL DEFAULT 0 CHECK (total_count >= 0),
    status INTEGER NOT NULL DEFAULT 1 CHECK (status IN (0, 1, 2)),
    remark TEXT,
    last_login_time INTEGER,
    last_login_ip TEXT,
    create_time INTEGER NOT NULL DEFAULT (unixepoch()),
    update_time INTEGER NOT NULL DEFAULT (unixepoch()),
    deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
) STRICT;

CREATE TABLE IF NOT EXISTS fp_shop (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    merchant_id INTEGER NOT NULL REFERENCES fp_merchant(id) ON DELETE RESTRICT,
    shop_no TEXT NOT NULL UNIQUE,
    shop_name TEXT NOT NULL,
    description TEXT,
    contact_name TEXT,
    contact_phone TEXT,
    total_amount_cents INTEGER NOT NULL DEFAULT 0 CHECK (total_amount_cents >= 0),
    total_count INTEGER NOT NULL DEFAULT 0 CHECK (total_count >= 0),
    status INTEGER NOT NULL DEFAULT 1 CHECK (status IN (0, 1)),
    create_time INTEGER NOT NULL DEFAULT (unixepoch()),
    update_time INTEGER NOT NULL DEFAULT (unixepoch()),
    deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
) STRICT;
CREATE INDEX IF NOT EXISTS idx_shop_merchant_id ON fp_shop(merchant_id);

CREATE TABLE IF NOT EXISTS fp_merchant_channel (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    channel_name TEXT NOT NULL,
    merchant_id INTEGER NOT NULL REFERENCES fp_merchant(id) ON DELETE RESTRICT,
    pay_type TEXT NOT NULL CHECK (pay_type IN ('wxpay', 'alipay')),
    status INTEGER NOT NULL DEFAULT 1 CHECK (status IN (0, 1)),
    template TEXT,
    remark TEXT,
    create_time INTEGER NOT NULL DEFAULT (unixepoch()),
    update_time INTEGER NOT NULL DEFAULT (unixepoch()),
    deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
) STRICT;
CREATE INDEX IF NOT EXISTS idx_channel_merchant_id ON fp_merchant_channel(merchant_id);
CREATE INDEX IF NOT EXISTS idx_channel_pay_type ON fp_merchant_channel(pay_type);

CREATE TABLE IF NOT EXISTS fp_pay_qrcode (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    merchant_id INTEGER NOT NULL REFERENCES fp_merchant(id) ON DELETE RESTRICT,
    channel_id INTEGER REFERENCES fp_merchant_channel(id) ON DELETE RESTRICT,
    shop_id INTEGER NOT NULL REFERENCES fp_shop(id) ON DELETE RESTRICT,
    pay_type TEXT NOT NULL CHECK (pay_type IN ('wxpay', 'alipay')),
    qrcode_name TEXT,
    qrcode_url TEXT,
    total_amount_cents INTEGER NOT NULL DEFAULT 0 CHECK (total_amount_cents >= 0),
    total_count INTEGER NOT NULL DEFAULT 0 CHECK (total_count >= 0),
    status INTEGER NOT NULL DEFAULT 1 CHECK (status IN (0, 1)),
    sort_weight INTEGER NOT NULL DEFAULT 0,
    create_time INTEGER NOT NULL DEFAULT (unixepoch()),
    update_time INTEGER NOT NULL DEFAULT (unixepoch()),
    deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1))
) STRICT;
CREATE INDEX IF NOT EXISTS idx_qrcode_merchant_id ON fp_pay_qrcode(merchant_id);
CREATE INDEX IF NOT EXISTS idx_qrcode_channel_id ON fp_pay_qrcode(channel_id);
CREATE INDEX IF NOT EXISTS idx_qrcode_shop_id ON fp_pay_qrcode(shop_id);
CREATE INDEX IF NOT EXISTS idx_qrcode_pay_type ON fp_pay_qrcode(pay_type);
CREATE INDEX IF NOT EXISTS idx_qrcode_status_weight ON fp_pay_qrcode(status, sort_weight DESC);

CREATE TABLE IF NOT EXISTS fp_pay_order (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_no TEXT NOT NULL UNIQUE,
    out_trade_no TEXT NOT NULL,
    merchant_id INTEGER NOT NULL REFERENCES fp_merchant(id) ON DELETE RESTRICT,
    shop_id INTEGER REFERENCES fp_shop(id) ON DELETE RESTRICT,
    qrcode_id INTEGER REFERENCES fp_pay_qrcode(id) ON DELETE RESTRICT,
    pay_type TEXT NOT NULL CHECK (pay_type IN ('wxpay', 'alipay')),
    pay_method TEXT NOT NULL DEFAULT 'page' CHECK (pay_method IN ('page', 'api')),
    amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
    pay_amount_cents INTEGER CHECK (pay_amount_cents IS NULL OR pay_amount_cents >= 0),
    subject TEXT NOT NULL,
    status INTEGER NOT NULL DEFAULT 0 CHECK (status IN (0, 1, 2, 3)),
    notify_url TEXT,
    return_url TEXT,
    notify_status INTEGER NOT NULL DEFAULT 0 CHECK (notify_status IN (0, 1, 2)),
    notify_count INTEGER NOT NULL DEFAULT 0 CHECK (notify_count >= 0),
    last_notify_time INTEGER,
    pay_time INTEGER,
    expire_time INTEGER NOT NULL,
    client_ip TEXT,
    ext_param TEXT,
    create_time INTEGER NOT NULL DEFAULT (unixepoch()),
    update_time INTEGER NOT NULL DEFAULT (unixepoch()),
    UNIQUE (merchant_id, out_trade_no)
) STRICT;
CREATE INDEX IF NOT EXISTS idx_order_merchant_id ON fp_pay_order(merchant_id);
CREATE INDEX IF NOT EXISTS idx_order_shop_id ON fp_pay_order(shop_id);
CREATE INDEX IF NOT EXISTS idx_order_status ON fp_pay_order(status);
CREATE INDEX IF NOT EXISTS idx_order_notify_status ON fp_pay_order(notify_status);
CREATE INDEX IF NOT EXISTS idx_order_create_time ON fp_pay_order(create_time DESC);
CREATE INDEX IF NOT EXISTS idx_order_pay_time ON fp_pay_order(pay_time DESC);
