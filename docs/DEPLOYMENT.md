# Arch Linux 原生部署

生产只需要 Rust 二进制、SQLite 文件、两套静态前端、systemd 和 nginx。推荐在性能
较好的构建机完成构建再上传，避免单核服务器编译时耗尽 CPU。

## 1. 构建与验证

```bash
cargo test --workspace --all-targets --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo build --release --locked --package fastpay-server

(cd fastpay-admin && npm ci --no-audit --no-fund && npm run build)
(cd fastpay-merchant && npm ci --no-audit --no-fund && npm test && npm run build)
```

`packaging/aur/` 会从源码构建。资源紧张的生产服务器应使用
`packaging/aur-bin/`：它下载 GitHub Release 中已经构建好的 Rust 二进制和两套 Vue
静态文件，`makepkg` 只进行校验和打包，不运行 Cargo、Node.js 或 npm。两个包都不依赖
JVM 或数据库守护进程，并互相冲突，不能同时安装。

## 2. 用户、目录与配置

```bash
sudo systemd-sysusers packaging/aur/api-lmm-best-pay.sysusers
sudo systemd-tmpfiles --create packaging/aur/api-lmm-best-pay.tmpfiles
sudo install -d -m 0755 /etc/api-lmm-best-pay
sudo install -m 0640 -o root -g fastpay-server \
  deploy/archdmit/server.env.example /etc/api-lmm-best-pay/server.env
sudoedit /etc/api-lmm-best-pay/server.env
```

必须设置随机 JWT 密钥、管理员初始密码、页面域名、回调地址和平台 Ed25519 私钥。
首次部署可生成 Base64 32 字节种子，写入 `FASTPAY_PLATFORM_PRIVATE_KEY` 后长期保存：

```bash
openssl rand -base64 32
```

轮换该私钥会使商户端保存的平台公钥立即失效，必须协调更新。数据库 URL 使用：

```text
sqlite:///var/lib/api-lmm-best-pay/fastpay.db
```

已有管理员不会被环境中的初始账号覆盖。订单超时小于 10 分钟时服务拒绝启动。

## 3. systemd 与 CPU 配额

```bash
sudo install -m 0755 target/release/fastpay-server /usr/bin/
sudo install -m 0644 deploy/archdmit/fastpay-server.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now fastpay-server.service
sudo systemctl show fastpay-server -p CPUQuotaPerSecUSec -p MemoryCurrent -p NRestarts
```

模板包含 `CPUQuota=20%`，即最多使用一个逻辑 CPU 的 20%。这样 nginx 和同机 API
中转仍有余量。不要在生产服务器无配额运行 Cargo、npm 或 AUR 构建。

## 4. nginx

复制 `deploy/archdmit/nginx-fastpay.conf`，替换域名、TLS 端口和证书路径：

```bash
sudo nginx -t
sudo systemctl reload nginx
```

只公开 nginx TLS 端口，不开放 7001。验证管理端、商户端、支付页、API 和 WebSocket。

## 5. 备份与升级

升级前停止短暂写入或使用 SQLite backup API，保存数据库和环境文件：

```bash
sudo install -d -m 0700 /var/backups/api-lmm-best-pay
sudo sqlite3 /var/lib/api-lmm-best-pay/fastpay.db \
  ".backup '/var/backups/api-lmm-best-pay/fastpay.db'"
sudo chmod 0600 /var/backups/api-lmm-best-pay/fastpay.db
```

替换二进制和静态文件后重启服务，再检查健康接口、日志和数据库完整性。首次从旧系统
切换时保留旧数据库 dump；确认回滚窗口结束后即可卸载旧运行时和清理其包缓存。
