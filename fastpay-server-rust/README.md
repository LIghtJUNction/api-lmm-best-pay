# FastPay Rust server

This is the SQLite-backed replacement for `fastpay-server`. It runs beside the
Java service during migration and retains both direct routes (`/api/...`) and
the production context prefix (`/fastpay-server/api/...`).

## Runtime

- Axum + Tokio
- SQLx with SQLite only
- WAL journaling, foreign keys, a 5-second busy timeout, and a four-connection pool
- integer-cent monetary storage
- Unix-second timestamps
- a hard minimum order lifetime of 10 minutes

```bash
cp .env.example .env
mkdir -p data
set -a; source .env; set +a
cargo run --release
```

The service creates and migrates the SQLite database on startup. `cargo test`
uses isolated temporary databases.

## Compatibility already implemented

- `POST /api/pay/create`
- `POST /api/pay/submit`
- `GET /api/pay/query`
- `GET /api/pay/page/{orderNo}`
- `GET /api/pay/status/{orderNo}`
- `GET /api/pay/result/{orderNo}`
- `POST /api/notify/callback`
- `GET /ws/pay/{merchantNo}/{outTradeNo}`
- legacy uppercase MD5 merchant signatures
- listener HMAC-SHA256 signatures
- atomic payment confirmation and aggregate updates
- merchant callback delivery and 1/2/4/8/16-minute retry scheduling

## One-time legacy migration

The migration utility is intentionally separate from the production binary.
It creates a new database and refuses to overwrite an existing file.

```bash
python -m pip install pymysql
export FASTPAY_LEGACY_MYSQL_DSN='mariadb://USER:PASSWORD@HOST/bigbear_fastpay'
python tools/migrate_mysql_to_sqlite.py \
  --source-timezone UTC \
  --output ./data/fastpay-migrated.db
```

Use `--source-timezone Asia/Shanghai` only if the legacy JVM stored local China
time. The ArchDmit Java process currently runs in UTC, so its production export
should use the default shown above.

Before switching traffic, compare the six verified row counts, run the payment
smoke test on a separate port, and retain the MariaDB snapshot for rollback.
