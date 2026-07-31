# api-lmm-best-pay Arch package

The package builds one Rust/Axum backend and the two Vue frontends from the
signed `v0.1.0` source tag. Runtime state is stored in SQLite; no JVM or
database daemon is installed.

For low-resource servers, use `api-lmm-best-pay-bin` from `packaging/aur-bin/`.
It installs the GitHub Release binary and precompiled frontend assets without
running Cargo or npm locally.

## Build

```bash
makepkg -s
sudo pacman -U "$(makepkg --packagelist)"
```

The build needs Rust 1.85 or newer, Node.js, npm, Git and Python. `check()` runs
all Rust tests, the one-time legacy migration tests, and the merchant expiry
regression test.

## Configure and start

1. Replace every placeholder in `/etc/api-lmm-best-pay/server.env`.
2. Copy `nginx.conf.example` from `/usr/share/doc/api-lmm-best-pay/` into a
   site-owned nginx configuration and replace its TLS placeholders.
3. Validate nginx and start the service:

```bash
sudo nginx -t
sudo systemctl enable --now fastpay-server.service
```

The backend listens on `127.0.0.1:7001`. systemd limits it to 20% of one CPU so
the reverse proxy and API relay retain capacity. SQLite is created and migrated
automatically at `/var/lib/api-lmm-best-pay/fastpay.db`.

## Installed layout

```text
/usr/bin/fastpay-server
/usr/share/api-lmm-best-pay/
├── tools/migrate_mysql_to_sqlite.py
└── web/
    ├── fastpay-admin/
    └── fastpay-merchant/
/etc/api-lmm-best-pay/server.env
/var/lib/api-lmm-best-pay/fastpay.db
/usr/lib/systemd/system/fastpay-server.service
```

Configuration and state are intentionally preserved after package removal.
The migration utility is optional and only exists for importing an old system;
it is not part of normal runtime operation.
