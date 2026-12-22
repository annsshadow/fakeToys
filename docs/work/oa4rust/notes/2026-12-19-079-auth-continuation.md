# auth crate 认证面续审（t656）· 078 续篇

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 接 t655（note 078）。本轮静态读了 `crates/auth/src` 与 `crates/shared_http/src/rate_limit.rs`；**未起 PG 实测**。零代码改动。

## 结论表（1–4）

| # | 问题 | 判定 | 证据 |
|---|---|---|---|
| 1 | 登录路由挂了哪条限流？默认阈值？按 IP 还是账号？成功/失败都计数吗？ | **部分确证** | 限流设施存在：`shared_http/src/rate_limit.rs:79` `RateLimiter`（每小时窗口 `:114`，`MAX_KEYS` 逐出 `:56-57`，后台清理 `:94-101`）；auth router 以 `Extension` 注入（`auth/src/lib.rs:1103`，签名 `:1025`）。**未确证**：具体哪条路由调用它、`OA4RUST_AUTH_RATE_LIMIT` 的默认值与 key 口径（IP/账号）、成功是否计数 —— `auth/src` 内没有找到读取该环境变量的点。 |
| 2 | 口令校验 bcrypt/argon2（常量时间）？失败与不存在用户可区分吗？ | **部分确证** | 哈希是 bcrypt：`auth/src/password.rs:17-21`（`{bcrypt}` 前缀、cost 10）；校验在 `auth/src/lib.rs:276` 走 `spawn_blocking`（bcrypt 60-100ms CPU 活），`locked` 检查 `:257`。bcrypt 的校验本身是常量时间比较。**未确证**：「用户不存在」与「口令错」的文案/耗时是否可区分（需读 `:198-260` 的失败分支并实测）。 |
| 3 | 验证码成功后立即失效？绑定用户？ | **未确证** | t655 已见 `personal/src/reset.rs:38-40`（TTL/次数）但一次性语义未读到；本轮未再展开 sms/reset 的成功分支。 |
| 4 | 实测：并发 100 次错口令 → 限流；正确口令确认锁定语义 | **未做** | 需要一次性 PG + 起 router（shared_testkit 模式）。本轮预算内未执行，如实记录。 |

## 已确证的事实（可引用）

- 口令哈希是 bcrypt，cost 10，存 `{bcrypt}` 前缀；旧 MD5/DES 会在登录时 rehash（`auth/src/lib.rs:315` 注释）。
- 登录查询带 `locked = false AND deleted_at IS NULL`（`auth/src/lib.rs:230` 附近、`:492`、`:838`；`andfx.rs:76`），`locked` 可空按未锁定处理（`:250-252`）。
- 限流是共享实现（每小时窗口 + keys 上限 + 定期清理），auth 路由通过 `Extension` 拿到实例。

## 下一轮（未做）

1. 在 `shared`/`main` 里找 `OA4RUST_AUTH_RATE_LIMIT` 的读取与默认值，确认 key 是 IP 还是账号、失败/成功计数口径。
2. 读登录失败分支，对比「用户不存在 / 口令错 / locked」的文案与耗时。
3. 读 sms/reset 成功分支，确认验证码一次性与绑定。
4. 一次性 PG + router 并发 100 次实测（任务第 4 条）。

## 门禁

| 命令 | 退出码 | 说明 |
|---|---|---|
| `cargo check/clippy/fmt/定向测试` | SKIP | 零代码改动，如实标注 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |


## 附录（t659 后续，追加不覆盖）

| # | 原判定 | 最新结论 |
|---|---|---|
| 2 | 口令校验 bcrypt、枚举未确证 | **枚举已确证并修复（t659）**：用户不存在原为 401 且不跑 bcrypt，现改为 query_opt + dummy bcrypt + 统一 200 通用信封；真 DB 错误改 500。见 note 080。 |
