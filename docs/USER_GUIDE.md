# FAST 易支付使用与 API 指南

## 管理后台

首次启动由环境变量创建管理员。登录后可管理商户、店铺、通道、收款码和订单，并可
手动确认/关闭订单或重发商户通知。

管理员创建商户账号时不会生成或接触商户私钥。商户登录后可在“开发配置”中使用
浏览器 Web Crypto 本地生成 Ed25519 密钥对，公钥会自动填入。管理员只能查看公钥
是否已经配置。

## 商户后台

商户只能看到自己的数据。接入前依次完成：

1. 创建店铺并记录店铺编号。
2. 创建微信或支付宝通道。
3. 为店铺上传对应收款码。
4. 在开发配置中设置回调 URL。
5. 在开发配置中生成密钥对，复制或下载私钥备份，确认后登记自动填入的公钥。

## 签名

请求签名采用 Ed25519：

1. 移除 `sign` 字段并忽略空值。
2. 按参数名升序排列。
3. 用 `&` 拼接 `key=value`。
4. 使用 Base64 解码后的 32 字节商户私钥，对拼接结果的 UTF-8 字节签名。
5. 将 64 字节签名编码为标准 Base64，写入 `sign`。

密钥生命周期与 SSH 类似：私钥始终留在商户自己的设备、签名服务或密钥管理系统，
平台只接收标准 Base64 编码的 32 字节 Ed25519 公钥。商户前端生成时，私钥只存在于
当前页面内存，不写入浏览器存储，也不进入任何网络请求；必须当场复制或下载。轮换时
先生成并保存新密钥，再登记新公钥；保存成功后旧私钥立即失效。不要把私钥写入日志或
源代码仓库。

商户后台使用 `PUT /api/merchant/public-key` 登记公钥，请求体为：

```json
{
  "publicKey": "BASE64_ED25519_PUBLIC_KEY"
}
```

该接口要求商户登录令牌。响应以及之后的商户资料接口只包含公钥，不包含私钥。

Rust 示例：

```rust
use std::collections::BTreeMap;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signer, SigningKey};

fn sign(params: &BTreeMap<&str, String>, private_key: &str) -> Result<String, Box<dyn std::error::Error>> {
    let canonical = params
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("&");
    let seed: [u8; 32] = STANDARD.decode(private_key)?.try_into()
        .map_err(|_| "private key must contain 32 bytes")?;
    let signature = SigningKey::from_bytes(&seed).sign(canonical.as_bytes());
    Ok(STANDARD.encode(signature.to_bytes()))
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
  "sign": "BASE64_ED25519_SIGNATURE"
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

订单确认后服务向订单 `notifyUrl` 或商户默认回调 URL 发送表单。平台使用
`FASTPAY_PLATFORM_PRIVATE_KEY` 对非空参数（含 `signType=Ed25519`，不含 `sign`）
签名。商户从 `GET /api/info` 获取 `platformPublicKey` 验签，然后核对订单号和金额，
完成幂等业务处理后返回纯文本 `success`。其他响应会触发
1/2/4/8/16 分钟重试。

## WebSocket

连接：

```text
wss://your-domain/fastpay-server/ws/pay/{merchantNo}/{outTradeNo}
```

客户端可发送 `ping` 并接收 `pong`。业务消息类型包括 `PAY_SUCCESS`、
`PAY_TIMEOUT` 和 `PAY_CLOSED`。

## 监听端通知

自维护版 SmsForwarder 向 `POST /api/notify/callback` 发送通道 ID、包名、通知标题/内容、
接收时间、时间戳和 Ed25519 签名。设备私钥只保存在手机；商户后台仅登记设备公钥并
生成所需模板。手机换机或主动轮换密钥后，必须重新登记公钥。

## 常见问题

- “签名验证失败”：检查空值过滤、字段命名、排序、UTF-8 编码、秒级时间戳、Base64
  编码以及私钥是否与商户后台公钥匹配。
- 页面立即显示过期：确认前端把 Unix 秒转换成毫秒。
- “当前管理员未配置支付信息”：确认目标商户下存在启用店铺、通道和匹配支付类型的
  启用收款码。
- 回调未成功：检查 URL 可达、响应为纯文本 `success`，并查看订单通知状态。
