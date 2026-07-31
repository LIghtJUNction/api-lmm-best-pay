# Arch Linux 原生部署

本方案使用 Java 17、MariaDB、systemd 和 nginx。后端与 Demo 只监听回环地址，
nginx 在一个独立的 TLS 端口提供静态前端、API、WebSocket 和可选 Demo。
模板位于 `deploy/archdmit/`，其中 `__...__` 必须替换为本机实际值。

## 1. 安装与构建

```bash
sudo pacman -S --needed jdk17-openjdk maven mariadb nginx nodejs npm
mariadb-install-db --user=mysql --basedir=/usr --datadir=/var/lib/mysql
sudo systemctl enable --now mariadb

(cd fastpay-server && mvn clean package)
(cd fastpay-demo && mvn clean package)
(cd fastpay-admin && npm ci && npm run build)
(cd fastpay-merchant && npm ci && npm run build)
```

创建互不共享组的两个系统用户。将两个 JAR 安装到 `/opt/fastpay/lib/`，将管理端与
商户端的 `dist/` 分别复制到 `/opt/fastpay/web/fastpay-admin/` 和
`/opt/fastpay/web/fastpay-merchant/`：

```bash
sudo groupadd --system fastpay-server
sudo useradd --system --gid fastpay-server --home-dir /opt/fastpay/server --shell /usr/bin/nologin fastpay-server
sudo groupadd --system fastpay-demo
sudo useradd --system --gid fastpay-demo --home-dir /opt/fastpay/demo --shell /usr/bin/nologin fastpay-demo
sudo install -d -m 0750 -o fastpay-server -g fastpay-server /opt/fastpay/server/logs
sudo install -d -m 0750 -o fastpay-demo -g fastpay-demo /opt/fastpay/demo/logs
sudo install -d -m 0755 /opt/fastpay/lib /opt/fastpay/web/fastpay-admin /opt/fastpay/web/fastpay-merchant
```

## 2. 数据库与环境

使用 `fastpay-server/src/main/resources/db/init.sql` 初始化库，再创建仅拥有该库权限的
数据库用户。脚本使用 `CREATE TABLE IF NOT EXISTS`，可安全重复用于空库初始化，
但不会迁移已有表结构；版本升级前仍需审查并执行专门迁移。不要让应用使用
MariaDB root 账号。

服务端与公共 Demo 使用不同身份和环境文件。分别复制模板、替换占位符，并确保每个
服务只能读取自己的配置：

```bash
sudo install -d -m 0755 -o root -g root /etc/fastpay
sudo install -m 0640 -o root -g fastpay-server deploy/archdmit/server.env.example /etc/fastpay/server.env
sudo install -m 0640 -o root -g fastpay-demo deploy/archdmit/demo.env.example /etc/fastpay/demo.env
sudoedit /etc/fastpay/server.env
sudoedit /etc/fastpay/demo.env
```

`demo.env` 不得包含数据库、JWT 或管理员变量；`server.env` 不得包含商户 API
Secret。两个服务用户不属于对方的组，因此不能读取对方的 root-owned `0640`
环境文件。

生产必需变量：

- 服务端：`FASTPAY_DB_URL`、`FASTPAY_DB_USERNAME`、`FASTPAY_DB_PASSWORD`、
  `FASTPAY_JWT_SECRET`、`FASTPAY_ADMIN_USERNAME`、`FASTPAY_ADMIN_PASSWORD`、
  `FASTPAY_PAGE_DOMAIN`、`FASTPAY_CALLBACK_URL`
- Demo：`FASTPAY_MERCHANT_NO`、`FASTPAY_SHOP_NO`、`FASTPAY_API_SECRET`、
  `FASTPAY_GATEWAY_URL`、`FASTPAY_DEMO_NOTIFY_URL`、`FASTPAY_DEMO_RETURN_URL`

JWT 密钥应为随机高熵值。首次创建管理员后，环境中的管理员密码仍需妥善保护；
已有管理员不会被启动配置覆盖。两个应用都会在 `prod` profile 启动时拒绝空值、
示例占位符、无效 URL 或过短的 JWT 密钥。

## 3. systemd

安装两个 unit 模板，确认 JAR 文件名与路径，然后启动：

```bash
sudo install -m 0644 deploy/archdmit/fastpay-server.service /etc/systemd/system/
sudo install -m 0644 deploy/archdmit/fastpay-demo.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now fastpay-server fastpay-demo
sudo systemctl status fastpay-server fastpay-demo
```

服务端默认监听 `127.0.0.1:7001`，Demo 默认监听 `127.0.0.1:7002/demo`。用
`ss -lntp` 验证它们没有绑定公网地址。

## 4. nginx 与 TLS

复制 `deploy/archdmit/nginx-fastpay.conf`，替换域名、专用 TLS 端口和证书路径，
并先检查端口及 location 不与现有配置冲突：

```bash
sudo nginx -t
sudo systemctl reload nginx
```

最终入口包括 `https://YOUR_DOMAIN:YOUR_TLS_PORT/fastpay-admin/`、
`/fastpay-merchant/` 与 `/demo/`。不要将 7001 或 7002 直接开放到公网。部署后
验证登录角色隔离、Demo 导航/表单/轮询、WebSocket 升级、回调地址和证书，
并检查 `journalctl -u fastpay-server -u fastpay-demo` 中没有敏感值。
