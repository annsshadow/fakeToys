# 会话与令牌生命周期审计（t632）

- 日期：2026-12-20
- 范围：`shared_http/src/session.rs`、`shared_http/src/middleware/{token.rs,rbac.rs}`、`auth/src/lib.rs`
- 结论：**未确认到真缺陷；零代码改动**（本 note 之外未写仓库）。唯一的竞态是刷新并发产生两个会话（M-low，记录）。

## 1. 状态机与存储

```
登录 login(auth/lib.rs:200) ──> SessionManager::create_session(session.rs:216)
                                   ├─ 内存: sessions: RwLock<HashMap<token, Session>>（:28-33 区）
                                   └─ PG  : auth_session(token PK, person_id, expires_at, created_at)（persist_to_db :251）
请求 ──> validate_session(token)（:378）
         ① 内存命中且 expires_at > now 且人未禁用 → ok（:385-391）
         ② 内存命中但过期 → remove_session → None（:393-401）
         ③ 未命中 → 负缓存（:404-413）→ PG（:417-424，WHERE token=$1 AND expires_at > NOW()）
               → 人未禁用则回填内存（:449-452）；无行写负缓存（:455-457）
刷新 refresh(auth/lib.rs:397) ──> validate(old) → create_session(new) → remove_session(old)
注销 logout(:432) / remove_session(:490) ──> 内存删 + PG 删
改密/封禁 ──> broadcast_logout(:538) 清内存；阈值扫描 scan_threshold_once(:156) 读 auth_token_threshold
禁用闸 person_is_disabled(:338)：30s TTL 缓存（有意的传播延迟）
```

## 2. 逐条判据

| 判据 | 证据 | 结论 |
|---|---|---|
| 过期判据时钟/单位 | `:385` `s.expires_at > Utc::now().naive_utc()`（同为 NaiveDateTime UTC）；`:421` SQL `expires_at > NOW()`；`create_session` 用 `auth_config.session_ttl_seconds` | **无错误**。边界是严格大于（等于即过期，fail-closed）。应用与 DB 时钟偏差只影响提前/延后过期，内存检查会兜住 |
| 吊销后旧令牌是否真失效（缓存） | `remove_session`（:490）同时删内存与 PG；`broadcast_logout`（:538）清内存；`:387-390/:445-448` 禁用即删 | **失效**。负缓存只缓存「无效」，不会把已吊销令牌缓存成有效 |
| 刷新是否可重放/延长已吊销会话 | `refresh` 先 `validate_session`（`:412-415`），已吊销 → `None` → 401，**不会延长**；刷新后旧 token 被删（`:421`），重放旧 token → 401 | **不可延长**。并发两次刷新会各自 create 再 remove，留下**两个**新会话（同一用户）—— M-low，非越权 |
| 并发刷新/注销是否丢更新 | `remove_session` 是「删内存键 + DELETE 行」，无版本号；并发 refresh 的结果是双会话（上一条），不是丢失吊销 | 记录，不修（影响面 = 同一用户多一个有效会话） |
| 令牌是否跨用户串用 | 会话以 token 为键、`person_unique` 随会话存取；`verify_and_extract` 校验 HMAC（:178-197）；`whoami` 按 `unique_id` 查人（auth/lib.rs:452-480） | **不会** |
| 已有测试是否把错误行为钉成正确 | `disabled_person_session_is_rejected`、`remove_session_removes_only_the_target_token`、`validate_evicts_expired_entry_instead_of_leaving_it`、`pg_broadcast_logout_clears_memory_sessions_before_threshold`、`test_captcha_*` 等 | **没有**发现「吊销后仍断言 200」之类的错误钉子 |

## 3. 为何不改

- 没有越权/串用/延长已吊销会话的路径；过期判据没有单位或时区错误。
- 并发刷新双会话是同用户多一个有效会话，修它要引入「原子消费旧 token」（`DELETE … WHERE token=$1 RETURNING`）并处理重试语义，收益小于改动面；已记录为后续候选。
- 30s 禁用缓存是已写明的有意取舍（`session.rs` 注释）。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

无代码改动，未起带库 PG。未碰 `.local.keys`，未 git add/commit/push。
