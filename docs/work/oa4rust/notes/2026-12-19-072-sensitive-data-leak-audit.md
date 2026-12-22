# 日志与错误信息敏感数据泄露审计（t610）

- 日期：2026-12-20
- 范围：`oa4rust/backend/crates/*/src`（排除测试/生成文件）
- 结论：**1 个真缺陷（一次性验证码进日志）已修**；其余命中为 PII/误报，白名单与判据见 §3。

## 1. 方法

1. 扫 `tracing::{warn,error,info,debug,trace}!`（含简写宏）的实参，命中敏感词（password/token/secret/authorization/cookie/credential/dsn/database_url/body/payload/mobile/phone/id_card/identity/email/private_key）即记候选。
2. 对每个候选读上下文，判断值是否能由请求触发并落到日志/响应。
3. 另查 `AppError` 的响应文案是否会带出 SQL/路径/堆栈。

命中总数：**6** 处（其中 1 处是消息文字里的同名词，非插值）。

## 2. 逐条判定

| 位置 | 内容 | 判定 |
|---|---|---|
| `crates/personal/src/regist.rs:215/218` | `info!("[SMS:mock] code={} credential={}", code, credential)` | **真缺陷（已修）**：验证码是一次性凭据，落日志等于谁能读日志谁就能完成注册/重置。 |
| `crates/auth/src/two_factor.rs:83-86` | `warn!("LDAP auth failed for two_factor user {}", req.credential)` | **PII，记录不改**：只记账号标识（不是口令/验证码/会话）。 |
| `crates/shared_http/src/session.rs:377` | `debug!(token_prefix = %&token[..min(8)])` | **白名单**：仅前 8 字符且 DEBUG；不足以伪造。 |
| `crates/shared_http/src/session.rs:559` | `debug!(person = %person_unique, expired_count)` | **安全**：记 user id 与计数，不记姓名。 |
| `crates/shared_http/src/middleware/token.rs:167` | 消息文字含 "credential"，实际只记 `path` | **误报**。 |

## 3. 白名单与判据

- 允许：账号/user id、路径、状态码、计数、token **前缀**（≤8 字符，DEBUG）、trace id。
- 禁止：口令、验证码/一次性 token、完整会话 token、私钥、连接串、请求体原文、Authorization/Cookie 头。

**错误响应面**：`AppError::response_message()`（`shared_db/src/error.rs:139-145`）对 `InternalWithSource` 固定返回 `internal server error`；SQL 原文只出现在**服务端日志**（`source_for_log`，`:130-132`），不进用户响应。→ 不是泄露（SQL 进日志属内部排障，可接受）。

## 4. 修复与测试

`personal/src/regist.rs`：把日志行抽成纯函数

```rust
fn sms_gateway_log(gateway: &str, credential: &str) -> String {
    format!("[SMS:{gateway}] code issued credential={credential}")
}
```

调用处不再把 `code` 拼进日志（`let _code = reset_store.issue(credential).await;` 保留发码副作用）。

单测 `t610_log_hygiene_tests::sms_gateway_log_never_carries_the_code` 断言日志行**精确相等**：

GREEN：`regist::t610_log_hygiene_tests::sms_gateway_log_never_carries_the_code ... ok`

**注入反证**（把 `code=123456` 拼回日志，随后按 SHA256 还原一致）：

```
test regist::t610_log_hygiene_tests::sms_gateway_log_never_carries_the_code ... FAILED
assertion `left == right` failed
  left: "[SMS:mock] code=123456 credential=alice@P"
 right: "[SMS:mock] code issued credential=alice@P"
```

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 test -p personal t610_log_hygiene` | 0（1 passed） |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git add/commit/push。
