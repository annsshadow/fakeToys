# 自动化 Webhook 投递与优雅停机部署契约

适用范围：`processplatform_service_processing::automation_outbox` 后台投递 worker（t25/t58/t86）。

## 生产环境变量

```dotenv
# 必填：HMAC-SHA256 签名密钥；未配置时告警并投递不带签名的请求（不推荐生产）。
AUTOMATION_WEBHOOK_SECRET=<random-high-entropy-secret>

# 默认 DenyPrivate：拒绝回环/私网/链路本地/元数据地址，禁止重定向，DNS 解析结果同样校验（防 rebinding）。
# 仅当私有部署需要投递到内网 webhook 时显式设为 true；开启后 SSRF 防护失效，须确保规则配置权限可信。
# AUTOMATION_WEBHOOK_ALLOW_PRIVATE=false

# 后台轮询周期（秒，>=1，默认 30）。
# AUTOMATION_OUTBOX_INTERVAL_SECS=30

# SIGINT/SIGTERM 后等待 worker 退出的排空窗口（秒，>=1，默认 90 = 单次投递超时 60s + 30s 余量）。
# 设置为小于 65s 会告警：在途 webhook 可能被进程退出截断，租约到期后由其它 worker 重试。
# AUTOMATION_OUTBOX_DRAIN_SECS=90
```

## 安全要求（DenyPrivate）

- 生产默认策略为 `WebhookUrlPolicy::DenyPrivate`，同时拒绝 IP 字面量与 DNS 解析结果中的私网/回环/链路本地/组播/未指定/CGNAT 地址，并禁用 HTTP 重定向。
- 禁止把 `AUTOMATION_WEBHOOK_ALLOW_PRIVATE=true` 当成默认配置。只有受控内网部署、且自动化规则创建/修改权限已被管理员限制时，才允许显式放通；本地 fake webhook 测试使用 `HttpOutboxSender::new_with_policy(..., AllowPrivate)`，不依赖进程环境变量。
- 签名 material 为 `<body>\n<event_key>`，头为 `X-Automation-Signature: sha256=<hex>` 与 `X-Automation-Event-Id: <event_key>`；日志与错误不回显原始 URL（可能含 token），只记状态码与错误原因。

## 优雅停机与排空语义

- 收到 SIGINT/SIGTERM 后，`main.rs` 先调用 `request_outbox_worker_shutdown()`，再等待在途 HTTP 请求结束（默认 10s），最后调用 `await_outbox_worker_drain(outbox_drain_timeout())`。
- `run_outbox_once` 协作式停机：不抢占已经开始的那一次投递（单次上限 `OUTBOX_SEND_TIMEOUT_SECS=60s`，保证结果落库），但不会再发起新的投递；已认领未投递的行立即 `status=pending, lease_until=NULL, next_attempt_at=now()` 并清掉租约，避免白等最长 `20*60+60=1260s` 租约过期。
- 默认排空窗口 90s 覆盖单次 60s 投递超时 + 落库/调度余量；若配置更短且在途投递未结束，worker 超时返回 false，`main.rs` 记 error。该行仍保留租约，到期后被其它 worker 重新认领（at-least-once，不会永久丢失），因此接收端需按 `X-Automation-Event-Id` 幂等。
