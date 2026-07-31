# FAST 易支付使用与 API 指南

## 管理后台

首次启动由环境变量创建管理员。登录后可管理商户、店铺、通道、收款码和订单，并可
手动确认/关闭订单或重发商户通知。

创建商户后，把登录账号交给商户本人。API Secret 应通过安全渠道交付；重置 Secret
会立即使旧签名失效。

## 商户后台

商户只能看到自己的数据。接入前依次完成：

1. 创建店铺并记录店铺编号。
2. 创建微信或支付宝通道。
3. 为店铺上传对应收款码。
4. 在开发配置中设置回调 URL。
5. 使用商户编号、店铺编号和 API Secret 进行签名下单。

## 签名

请求签名采用兼容协议：

1. 移除 `sign` 字段并忽略空值。
2. 按参数名升序排列。
3. 用 `&` 拼接 `key=value`。
4. 追加 `&key=API_SECRET`。
5. 计算 MD5 并转为大写十六进制。

Rust 示例：

```rust
use std::collections::BTreeMap;

fn sign(params: &BTreeMap<&str, String>, secret: &str) -> String {
    let canonical = params
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("&");
    format!("{:X}", md5::compute(format!("{canonical}&key={secret}")))
}
```

## 创建订单

`POST /api/pay/create`，`Content-Type: application/json`：

```json
{
  "merchantNo": "YOUR_MERCHANT_NO",
  "outTradeNo": "ORDER202607310001",
  "shopNo": "YOUR_SHOP_NO",
  "amount": "10.00",
  "subject": "测试商品",
  "payType": "alipay",
  "timestamp": 1785468000,
  "sign": "UPPERCASE_MD5"
}
```

成功响应的 `expireTime` 是 Unix 秒，不是毫秒。前端转换为 `Date` 时应乘以 1000。
服务保证新订单至少有 600 秒有效期。

## 页面跳转支付

浏览器表单可直接 `POST /api/pay/submit`，字段与创建订单一致，另可提供：

- `returnUrl`：支付完成后的浏览器跳转地址
- `notifyUrl`：覆盖商户默认回调地址
- `extParam`：回调时原样返回的业务字段

## 查询订单

`GET /api/pay/query` 使用 `merchantNo`、`outTradeNo`、`timestamp` 和 `sign`。支付页面
还可读取：

- `GET /api/pay/page/{orderNo}`
- `GET /api/pay/status/{orderNo}`
- `GET /api/pay/result/{orderNo}`

## 商户回调

订单确认后服务向订单 `notifyUrl` 或商户默认回调 URL 发送表单。商户必须复算签名、
核对订单号和金额，完成幂等业务处理后返回纯文本 `success`。其他响应会触发
1/2/4/8/16 分钟重试。

## WebSocket

连接：

```text
wss://your-domain/fastpay-server/ws/pay/{merchantNo}/{outTradeNo}
```

客户端可发送 `ping` 并接收 `pong`。业务消息类型包括 `PAY_SUCCESS`、
`PAY_TIMEOUT` 和 `PAY_CLOSED`。

## 监听端通知

监听软件向 `POST /api/notify/callback` 发送通道 ID、包名、通知标题/内容、接收时间、
时间戳和 HMAC-SHA256 签名。商户后台的通道模板会生成所需配置。不要公开通道 Secret。

## 常见问题

- “签名验证失败”：检查空值过滤、字段命名、排序、秒级时间戳和 Secret。
- 页面立即显示过期：确认前端把 Unix 秒转换成毫秒。
- “当前管理员未配置支付信息”：确认目标商户下存在启用店铺、通道和匹配支付类型的
  启用收款码。
- 回调未成功：检查 URL 可达、响应为纯文本 `success`，并查看订单通知状态。
