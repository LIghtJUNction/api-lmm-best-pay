# FAST 易支付

FAST 易支付是面向个人开发者和小型商户的自托管免签支付平台。后端完全使用
Rust，数据存储使用嵌入式 SQLite；生产运行不需要 JVM 或独立数据库服务。

## 功能

- 管理员与商户独立登录、权限隔离和数据看板
- 商户、店铺、支付通道、收款码与订单管理
- 页面跳转支付和 JSON API 下单
- 商户 API、平台回调和手机监听通知全链路 Ed25519 签名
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
├── Cargo.toml             # Rust workspace
├── crates/
│   └── fastpay-server/    # 唯一后端 crate 与 SQLite migrations
├── fastpay-admin/         # 管理后台
├── fastpay-merchant/      # 商户后台和支付页
├── deploy/archdmit/       # Rust-only systemd/nginx 模板
├── packaging/aur/         # 从源码构建的 Arch 包
├── packaging/aur-bin/     # 下载预构建后端和前端的 -bin Arch 包
└── docs/                  # 部署、架构和使用文档
```

## 本地运行

要求 Rust 1.85+、Node.js 22+ 和 npm。

```bash
cd crates/fastpay-server
cp .env.example .env
mkdir -p data
set -a; source .env; set +a
export FASTPAY_PLATFORM_PRIVATE_KEY="$(openssl rand -base64 32)"
cargo run --package fastpay-server
```

服务默认监听 `127.0.0.1:7002`，启动时会创建 SQLite 数据库并执行迁移。另开终端
启动前端：

```bash
(cd fastpay-admin && npm ci && npm run dev)
(cd fastpay-merchant && npm ci && npm run dev)
```

首次启动时，若管理员表为空，服务使用 `FASTPAY_ADMIN_USERNAME` 与
`FASTPAY_ADMIN_PASSWORD` 创建管理员。生产环境必须设置随机且至少 32 字节的
`FASTPAY_JWT_SECRET`，并持久化一份 Base64 编码的 32 字节
`FASTPAY_PLATFORM_PRIVATE_KEY`；不要在每次重启时重新生成平台签名私钥。

## 测试

```bash
cd crates/fastpay-server
cargo fmt --all -- --check
cargo test --workspace --all-targets --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
python -m unittest discover -s tools -p 'test_*.py'

cd ../../fastpay-admin
npm ci --no-audit --no-fund
npm run build

cd ../fastpay-merchant
npm ci --no-audit --no-fund
npm test
npm run build
```

版本 tag 会在 GitHub runner 上生成包含 Rust 服务和两套前端静态文件的
`api-lmm-best-pay-<版本>-x86_64.tar.zst`。资源紧张的服务器可使用
`packaging/aur-bin/`，安装过程中不会运行 Cargo、Node.js 或 npm。

## API

公网基础地址通常为 `https://your-domain/fastpay-server`。

| 方法 | 路径 | 说明 |
|---|---|---|
| `POST` | `/api/pay/submit` | 页面跳转支付 |
| `POST` | `/api/pay/create` | JSON 创建订单 |
| `GET` | `/api/pay/query` | 查询订单 |
| `GET` | `/api/pay/status/{orderNo}` | 支付页轮询状态 |
| `POST` | `/api/notify/callback` | 监听端收款通知 |
| `PUT` | `/api/merchant/public-key` | 登录商户登记自己的 Ed25519 公钥 |
| `PUT` | `/api/merchant/notify/public-key` | 登记手机监听设备的 Ed25519 公钥 |
| `GET` | `/ws/pay/{merchantNo}/{outTradeNo}` | WebSocket 推送 |

签名规则：移除 `sign`，忽略空值，按参数名排序成 `key=value`，用 `&` 连接；商户
使用 Ed25519 私钥签名该 UTF-8 原文，并把 64 字节签名编码成标准 Base64。平台只
保存商户在开发配置中登记的公钥；私钥由商户在本地生成和保管，永远不上传平台。具体字段见
[使用指南](docs/USER_GUIDE.md)。

### 在商户前端生成密钥

商户登录后进入“开发配置”，点击“生成密钥对”。浏览器通过 Web Crypto 在当前设备
生成 Ed25519 密钥：32 字节私钥只在当前页面内存中一次性显示，可复制或下载备份；
公钥会自动填入表单。确认已经保存私钥后，再点击“保存公钥”。

生成动作不会调用 FastPay API，也不会把私钥写入 `localStorage`。保存动作只发送：

```json
{"publicKey":"BASE64_ENCODED_32_BYTE_PUBLIC_KEY"}
```

该功能需要安全上下文，请通过 HTTPS 或 `localhost` 使用最新版 Chrome、Edge、Firefox
或 Safari。清空页面、刷新或离开路由后，未备份的私钥无法恢复。轮换公钥后，旧私钥
会立即失去签名能力，因此应先更新并验证商户自己的签名服务。

## 手机监听回调（SmsForwarder）

手机监听回调与商户业务 `notifyUrl` 是两条不同链路：SmsForwarder 把微信或支付宝
的收款通知发给 FastPay，FastPay 确认订单后才向商户的 `notifyUrl` 发送业务回调。

### 1. 从商户后台复制配置

登录商户后台，进入“消息通道”，为微信和支付宝分别创建并启用一个通道。点击通道
的“查看模板”，复制页面生成的回调地址、通道 ID 和消息模板。不要
照抄旧版截图中的 IP、端口或通道 ID；通道 ID 以当前后台列表为准，删除重建后可能
变化。随后在“店铺管理”的收款码配置中，把微信或支付宝收款码绑定到对应的消息通道；
服务只会用该通道的通知确认绑定到它的订单，不会跨通道按金额误匹配。

手机端必须使用自维护版
[`LIghtJUNction/SmsForwarder`](https://github.com/LIghtJUNction/SmsForwarder)。在该 App
的 Webhook 页面选择 `Ed25519（推荐）`，App 会在手机本地生成设备密钥。点击“复制公钥”，
将公钥粘贴到商户后台“监听设备公钥”并保存。私钥经过 Android Keystore 包装后只保存在
手机上，不显示、不上传，也不能填写到 FastPay。

生产环境的监听地址为：

```text
https://api.lmm.best:9443/fastpay-server/api/notify/callback
```

其他部署使用：

```text
https://<域名>[:TLS端口]/fastpay-server/api/notify/callback
```

### 2. 创建 Webhook 发送通道

在 SmsForwarder 的“发送通道”中点击 `+`，选择 `Webhook`。微信和支付宝必须分别
创建一个 Webhook；两者使用同一部手机的设备密钥和相同回调地址，但消息模板中的
`channelId` 不同。

- 请求方法：`POST`
- Header：`Content-Type: application/json`
- Webhook Server：使用上一步复制的监听地址
- 签名方式：`Ed25519（推荐）`
- 设备公钥：从 App 复制到 FastPay；私钥不需要也不允许导出到服务器
- 成功应答关键字：`操作成功`
- 代理：通常选择“无代理”

不要将成功应答关键字留空。为了兼容旧客户端，业务错误也可能使用 HTTP 200；使用
`操作成功` 可以避免 SmsForwarder 把“签名验证失败”等错误响应误判为成功。

微信消息模板，将 `CHANNEL_ID` 替换为微信通道的实际数字 ID：

```json
{"channelId":CHANNEL_ID,"packageName":"{{PACKAGE_NAME}}","title":"[title]","msg":"[org_content]","receiveTime":"[receive_time]","timestamp":"[timestamp]","signatureAlgorithm":"Ed25519","sign":"[sign]"}
```

支付宝消息模板，将 `CHANNEL_ID` 替换为支付宝通道的实际数字 ID：

```json
{"channelId":CHANNEL_ID,"packageName":"{{PACKAGE_NAME}}","title":"[title]","msg":"[org_content]","receiveTime":"[receive_time]","timestamp":"[timestamp]","signatureAlgorithm":"Ed25519","sign":"[sign]"}
```

`msg` 必须使用 `[org_content]` 传递原始通知正文，不能替换为 `[msg]`；否则微信通知的
`微信支付收款` 前缀可能丢失，FastPay 将无法解析到账金额。

SmsForwarder 自动生成 `[timestamp]`，并用手机内的 Ed25519 私钥生成 `[sign]`，不要
把它们换成固定值。签名原文会移除 `sign` 和空值，再按字段名排序并以 `key=value&...`
拼接，覆盖 `channelId`、`packageName`、`title`、`msg`、`receiveTime`、`timestamp` 和
`signatureAlgorithm`。签名使用标准 Base64；服务端只用已登记公钥验签。

### 3. 创建通知转发规则

支付宝规则选择“多重匹配”：

```text
并且 APP包名 等于 com.eg.android.AlipayGphone
并且 通知标题 包含 成功收款
发送通道：支付宝 Webhook
```

微信规则选择“多重匹配”：

```text
并且 APP包名 等于 com.tencent.mm
并且 通知标题 等于 微信收款助手
并且 通知内容 包含 微信支付收款
发送通道：微信 Webhook
```

不同应用版本的通知文本可能略有变化。如果规则没有命中，先在 SmsForwarder 的通知
记录中查看手机实际收到的包名、标题和内容，再收窄匹配条件；不要把规则设为转发全部
通知。

### 4. 手机权限和测试

必须授予 SmsForwarder“通知使用权”，允许微信、支付宝显示完整收款通知，并允许
SmsForwarder 后台运行、自启动。关闭针对它的电池优化、后台冻结和省电限制，同时
开启手机的“自动设置时间”和“自动设置时区”。手机时间与服务器相差超过约两分钟会
导致签名验证失败。

测试时先创建一笔小额、未过期的真实订单，再完成支付。正确链路为：

```text
支付通知出现 → 转发规则命中 → Webhook 返回“操作成功” → FastPay 订单变为支付成功
```

SmsForwarder 的“测试”按钮只能验证网络和签名；测试通知的标题、内容和金额通常无法
匹配真实待支付订单。若 Webhook 成功但订单未确认，请检查通道是否启用、通道类型是否
对应微信或支付宝、收款码是否绑定了该通道，以及通知金额是否与未过期订单完全一致。
SmsForwarder 因网络问题重试同一条通知是安全的：服务端会去重，不会把另一笔同金额
订单误判为已支付。

## 生产部署

Arch Linux 的 Rust-only 部署、SQLite 备份、systemd CPU 配额和 nginx 配置见
[部署指南](docs/DEPLOYMENT.md)。生产服务默认设置 `CPUQuota=20%`，为反向代理和
同机 API 中转保留 CPU。

旧数据导入工具位于
`crates/fastpay-server/tools/migrate_mysql_to_sqlite.py`。它只用于一次性迁移，不是
生产运行依赖；完成切换后可以卸载旧数据库服务。

## 文档

- [项目架构](docs/PROJECT.md)
- [使用与 API 对接](docs/USER_GUIDE.md)
- [Arch Linux 部署](docs/DEPLOYMENT.md)

## License

MIT
