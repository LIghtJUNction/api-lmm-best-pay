# FAST 易支付项目架构

## 运行结构

```text
浏览器
  ├─ /fastpay-admin/    管理后台静态文件
  ├─ /fastpay-merchant/ 商户后台与支付页静态文件
  └─ /fastpay-server/   nginx 反向代理
                         └─ Rust/Axum :7001
                              └─ SQLite + WAL
```

后端是单个 Rust 可执行文件。Axum 提供 HTTP/WebSocket 路由，Tokio 处理异步任务，
SQLx 负责 SQLite 查询与编译期迁移。金额以整数分存储，时间统一使用 Unix 秒。

## 核心模块

| 模块 | 职责 |
|---|---|
| `backoffice` | 管理员/商户登录、权限、资源与订单后台 API |
| `pay` | 下单、查询、支付页和结果页 API |
| `notify` | 监听端验签及订单确认 |
| `merchant_notify` | 商户回调发送与重试 |
| `websocket` / `hub` | 支付状态实时推送 |
| `db` / `migrations` | SQLite 连接策略与模式迁移 |
| `sign` / `auth` | 商户签名、密码和 JWT |

## 数据

SQLite 包含六张核心表：管理员、商户、店铺、通道、收款码和订单。连接启用：

- WAL journal
- foreign keys
- 5 秒 busy timeout
- 四连接池

服务启动时自动执行嵌入二进制的迁移。生产数据库文件必须仅服务用户可读写，并由
root 管理备份。

## 安全边界

- 管理员与商户 JWT 角色隔离
- 商户查询按 `merchant_id` 强制过滤
- BCrypt 保存新密码；仅为旧数据保留一次登录升级兼容
- JWT 密钥至少 32 字节
- systemd 启用文件系统、内核、设备和权限收紧
- 后端只监听回环地址，由 nginx 提供 TLS
- systemd `CPUQuota=20%` 避免影响同机中转服务

## 订单时序

```text
商户签名下单 → 原子选择收款码 → 创建至少 600 秒订单
    → 用户扫码 → 手机 Ed25519 签名通知 → 公钥验签并原子确认订单
    → WebSocket 推送 → 商户回调（失败则递增重试）
```

## 旧数据迁移

`tools/migrate_mysql_to_sqlite.py` 是离线、一次性工具。它创建新 SQLite 文件并拒绝
覆盖已有文件。迁移完成后需核对六表行数、运行 integrity/foreign-key 检查并保留
旧库快照，之后生产运行不再依赖旧数据库。
