# FAST 易支付

FAST 易支付是面向个人开发者和小型商户的自托管免签支付平台。后端完全使用
Rust，数据存储使用嵌入式 SQLite；生产运行不需要 JVM 或独立数据库服务。

## 功能

- 管理员与商户独立登录、权限隔离和数据看板
- 商户、店铺、支付通道、收款码与订单管理
- 页面跳转支付和 JSON API 下单
- MD5 商户签名与监听端 HMAC-SHA256 验签
- WebSocket 支付结果推送
- 商户异步回调及 1/2/4/8/16 分钟重试
- 订单有效期最少 10 分钟
- 旧系统数据一次性导入 SQLite

## 技术栈

| 层 | 技术 |
|---|---|
| 后端 | Rust 2024、Axum、Tokio、SQLx |
| 数据库 | SQLite（WAL、外键、自动迁移） |
| 前端 | Vue 3、Vite、Element Plus、ECharts |
| 部署 | systemd、nginx、Arch Linux 包 |

## 项目结构

```text
api-lmm-best-pay/
├── fastpay-server-rust/   # 唯一后端服务与 SQLite migrations
├── fastpay-admin/         # 管理后台
├── fastpay-merchant/      # 商户后台和支付页
├── deploy/archdmit/       # Rust-only systemd/nginx 模板
├── packaging/aur/         # Rust-only Arch 包
└── docs/                  # 部署、架构和使用文档
```

## 本地运行

要求 Rust 1.85+、Node.js 22+ 和 npm。

```bash
cd fastpay-server-rust
cp .env.example .env
mkdir -p data
set -a; source .env; set +a
cargo run
```

服务默认监听 `127.0.0.1:7002`，启动时会创建 SQLite 数据库并执行迁移。另开终端
启动前端：

```bash
(cd fastpay-admin && npm ci && npm run dev)
(cd fastpay-merchant && npm ci && npm run dev)
```

首次启动时，若管理员表为空，服务使用 `FASTPAY_ADMIN_USERNAME` 与
`FASTPAY_ADMIN_PASSWORD` 创建管理员。生产环境必须设置随机且至少 32 字节的
`FASTPAY_JWT_SECRET`。

## 测试

```bash
cd fastpay-server-rust
cargo fmt --all -- --check
cargo test --all-targets --locked
cargo clippy --all-targets --all-features --locked -- -D warnings
python -m unittest discover -s tools -p 'test_*.py'

cd ../fastpay-admin
npm ci --no-audit --no-fund
npm run build

cd ../fastpay-merchant
npm ci --no-audit --no-fund
npm test
npm run build
```

## API

公网基础地址通常为 `https://your-domain/fastpay-server`。

| 方法 | 路径 | 说明 |
|---|---|---|
| `POST` | `/api/pay/submit` | 页面跳转支付 |
| `POST` | `/api/pay/create` | JSON 创建订单 |
| `GET` | `/api/pay/query` | 查询订单 |
| `GET` | `/api/pay/status/{orderNo}` | 支付页轮询状态 |
| `POST` | `/api/notify/callback` | 监听端收款通知 |
| `GET` | `/ws/pay/{merchantNo}/{outTradeNo}` | WebSocket 推送 |

签名规则：移除 `sign`，忽略空值，按参数名排序成 `key=value`，用 `&` 连接，最后
追加 `&key=API_SECRET`，计算 MD5 并转为大写。具体字段见
[使用指南](docs/USER_GUIDE.md)。

## 生产部署

Arch Linux 的 Rust-only 部署、SQLite 备份、systemd CPU 配额和 nginx 配置见
[部署指南](docs/DEPLOYMENT.md)。生产服务默认设置 `CPUQuota=20%`，为反向代理和
同机 API 中转保留 CPU。

旧数据导入工具位于
`fastpay-server-rust/tools/migrate_mysql_to_sqlite.py`。它只用于一次性迁移，不是
生产运行依赖；完成切换后可以卸载旧数据库服务。

## 文档

- [项目架构](docs/PROJECT.md)
- [使用与 API 对接](docs/USER_GUIDE.md)
- [Arch Linux 部署](docs/DEPLOYMENT.md)

## License

MIT
