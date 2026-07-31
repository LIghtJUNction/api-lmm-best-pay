#!/usr/bin/env python3
"""One-time FastPay MariaDB/MySQL to SQLite migration.

The production Rust service never imports or links a MySQL driver. This tool is
kept separately and refuses to overwrite an existing SQLite database.
"""

from __future__ import annotations

import argparse
import os
import sqlite3
from datetime import UTC, datetime
from decimal import Decimal
from pathlib import Path
from typing import Any
from urllib.parse import unquote, urlparse
from zoneinfo import ZoneInfo


TABLES = (
    "fp_admin",
    "fp_merchant",
    "fp_shop",
    "fp_merchant_channel",
    "fp_pay_qrcode",
    "fp_pay_order",
)
MONEY_COLUMNS = {"total_amount", "amount", "pay_amount"}
TIME_COLUMNS = {
    "last_login_time",
    "create_time",
    "update_time",
    "last_notify_time",
    "pay_time",
    "expire_time",
}


def cents(value: Any) -> int | None:
    """Convert a legacy decimal amount to exact integer cents."""
    if value is None:
        return None
    decimal = Decimal(str(value))
    quantized = decimal.quantize(Decimal("0.01"))
    if decimal != quantized:
        raise ValueError(f"amount has more than two decimal places: {value}")
    return int(quantized * 100)


def epoch_seconds(value: Any, source_timezone: ZoneInfo) -> int | None:
    """Convert a legacy naive datetime to a UTC Unix timestamp."""
    if value is None:
        return None
    if isinstance(value, str):
        value = datetime.fromisoformat(value)
    if not isinstance(value, datetime):
        raise TypeError(f"unsupported datetime value: {value!r}")
    if value.tzinfo is None:
        value = value.replace(tzinfo=source_timezone)
    return int(value.astimezone(UTC).timestamp())


def parse_dsn(dsn: str) -> dict[str, Any]:
    """Parse a mysql:// or mariadb:// DSN without logging its password."""
    parsed = urlparse(dsn)
    if parsed.scheme not in {"mysql", "mariadb"} or not parsed.hostname:
        raise ValueError("FASTPAY_LEGACY_MYSQL_DSN must be a mysql:// or mariadb:// URL")
    database = parsed.path.removeprefix("/")
    if not database:
        raise ValueError("legacy DSN must include a database name")
    return {
        "host": parsed.hostname,
        "port": parsed.port or 3306,
        "user": unquote(parsed.username or ""),
        "password": unquote(parsed.password or ""),
        "database": unquote(database),
        "charset": "utf8mb4",
        "cursorclass": None,
    }


def legacy_connection(dsn: str):
    """Open the legacy database only when the optional dependency is installed."""
    try:
        import pymysql
    except ImportError as error:
        raise RuntimeError("install the one-time dependency with: pip install pymysql") from error
    options = parse_dsn(dsn)
    options["cursorclass"] = pymysql.cursors.DictCursor
    return pymysql.connect(**options)


def target_columns(connection: sqlite3.Connection, table: str) -> set[str]:
    return {row[1] for row in connection.execute(f'PRAGMA table_info("{table}")')}


def transform_row(
    row: dict[str, Any], target: set[str], source_timezone: ZoneInfo
) -> dict[str, Any]:
    transformed: dict[str, Any] = {}
    for key, value in row.items():
        target_key = f"{key}_cents" if key in MONEY_COLUMNS else key
        if target_key not in target:
            continue
        if key in MONEY_COLUMNS:
            value = cents(value)
        elif key in TIME_COLUMNS:
            value = epoch_seconds(value, source_timezone)
        elif key == "channel_id" and value not in {None, ""}:
            value = int(value)
        transformed[target_key] = value
    return transformed


def copy_table(source, target: sqlite3.Connection, table: str, timezone: ZoneInfo) -> int:
    with source.cursor() as cursor:
        cursor.execute(f"SELECT * FROM `{table}` ORDER BY `id`")
        rows = cursor.fetchall()
    columns = target_columns(target, table)
    for row in rows:
        transformed = transform_row(row, columns, timezone)
        names = tuple(transformed)
        placeholders = ", ".join("?" for _ in names)
        quoted_names = ", ".join(f'"{name}"' for name in names)
        target.execute(
            f'INSERT INTO "{table}" ({quoted_names}) VALUES ({placeholders})',
            tuple(transformed[name] for name in names),
        )
    return len(rows)


def migrate(dsn: str, output: Path, source_timezone: ZoneInfo) -> None:
    if output.exists():
        raise FileExistsError(f"refusing to overwrite existing database: {output}")
    output.parent.mkdir(parents=True, exist_ok=True)
    migrations = sorted((Path(__file__).parents[1] / "migrations").glob("*.sql"))
    source = legacy_connection(dsn)
    target = sqlite3.connect(output)
    try:
        target.execute("PRAGMA foreign_keys = ON")
        for migration in migrations:
            target.executescript(migration.read_text(encoding="utf-8"))
        target.execute("BEGIN IMMEDIATE")
        for table in TABLES:
            source_count = copy_table(source, target, table, source_timezone)
            target_count = target.execute(f'SELECT COUNT(*) FROM "{table}"').fetchone()[0]
            if source_count != target_count:
                raise RuntimeError(
                    f"row count mismatch for {table}: source={source_count}, target={target_count}"
                )
            print(f"{table}: {target_count} rows verified")
        target.commit()
        target.execute("PRAGMA wal_checkpoint(TRUNCATE)")
        print(f"migration complete: {output}")
    except Exception:
        target.rollback()
        target.close()
        output.unlink(missing_ok=True)
        raise
    finally:
        source.close()
        if output.exists():
            target.close()


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--source-timezone", default="UTC")
    args = parser.parse_args()
    dsn = os.environ.get("FASTPAY_LEGACY_MYSQL_DSN")
    if not dsn:
        parser.error("set FASTPAY_LEGACY_MYSQL_DSN in the environment")
    migrate(dsn, args.output.resolve(), ZoneInfo(args.source_timezone))


if __name__ == "__main__":
    main()
