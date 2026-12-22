# t951 oa4rust 吞错误审计续：safe_logout / qiyeweixin / auth rehash

日期：2026-12-21
任务：t951（attempt 2）
背景：t950 审计（`2026-12-21-t950-oa4rust-swallowed-errors.md`）列出的未修候选。

## 一、逐个取证

### 1. `auth/src/safe_logout.rs:35`（修复）

```rust
let _ = client.execute("INSERT INTO auth_token_threshold ... ON CONFLICT ...", &[...]).await;
```

- **失败后果**：`auth_token_threshold` 是多实例「全端登出」的失效广播载体（本实例另靠内存清理）。写失败时本实例内存 session 仍被清掉，但**其它实例的旧 token 继续有效**，而响应仍返回 `"all sessions invalidated"`。
- **既有契约**：文件内注释（:30-32）已记录同类事故：列类型错误被 `let _ =` 吞掉，导致「全端登出使旧 token 失效」从未真正生效。没有 best-effort 契约测试。
- **判定**：真候选，按「把失败当成功返回」修复为向上传播。

### 2. `auth/src/qiyeweixin.rs:280`（改为结构化日志）

- **失败后果**：企业微信登录时同步 `auth_person` 的 name/mobile/email 失败 → 用户资料停留在旧值（或空），但认证本身已成功。
- **判定**：可接受 best-effort（不应因资料同步失败而拒绝已通过企业微信认证的用户），但此前零信号。改为 `tracing::warn!` 留痕。

### 3. `auth/src/lib.rs:348`（改为结构化日志）

- **失败后果**：旧哈希（MD5/DES）未升级为 bcrypt；旧哈希仍可验证，登录不受影响，只是渐进加固静默失败。
- **判定**：可接受 best-effort，改为 `tracing::warn!` 留痕。

### 4. `shared_http/src/session.rs:276/496`（保留）

- `persist_to_db`（INSERT auth_session）与 `remove_session`（DELETE auth_session）在 PG 失败时静默。
- **既有契约**：注释写明 PG 是内存会话的持久化镜像；契约测试在 `session.rs` 的 `failing_pool_threshold_check_fails_open_and_persist_is_silent`（:1484）与 `failing_pool_logout_and_broadcast_degrade_gracefully`（:1505）中钉住「单实例降级」语义。
- **判定**：保留 best-effort。若改为传播错误会改变对外登出/登录行为，需要单独的产品决策，本任务不动。

## 二、修复（safe_logout.rs）

修前：

```rust
let _ = client.execute("INSERT INTO auth_token_threshold ...", &[..]).await;
```

修后：

```rust
client
    .execute("INSERT INTO auth_token_threshold ...", &[..])
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
```

（`shared::db::acquire(&pool).await?` 原本已传播连接错误；现在查询错误同样传播。）

## 三、失败路径测试

`crates/auth/src/safe_logout.rs` 的 `tests::safe_logout_propagates_threshold_write_failure`：

- 用 `pool_with_options("-c search_path=pg_catalog")`：连接真实库，但业务表不可见 → INSERT 必然失败（区别于不可达的失败池）。
- 内存 `SessionManager::new()` + `create_session` 造出有效 token（create_session 不依赖池）。
- 直接调用 handler，断言返回 `Err`。
- 需要 `DATABASE_URL`/`TEST_DATABASE_URL` 指向可达库；不可达时打印 skip（与 `auth/src/oidc.rs` 既有测试一致）。

## 四、注入反证

- 把修复还原为 `let _ = client.execute(..).await;` → 测试精确 FAILED
  （`safe_logout_propagates_threshold_write_failure`，断言「必须向上传播」）。
- 恢复后 `crates/auth/src/safe_logout.rs` SHA256
  = `E9C62E0D2121D4B6C1B446E45DE6C1C06C8B31B778325AF9586250CC1D4B4A91`，与修后基线一致；测试重新 PASS。

## 五、门禁

| 门禁 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | exit 0 |
| `cargo check --workspace --all-targets` | exit 0（46.48s） |
| `cargo test -p auth`（带库：`DATABASE_URL=postgres://...@127.0.0.1:55451/postgres`） | 见任务回执 |
| `field_inventory_snapshot.py --check` | exit 0：OK (handlers=685, selects=539, serialized_keys=81, unbacked_keys=97, unused_columns=46, unparsed=174) |
| `entity_nullability_audit.py --check` | exit 0：3 条基线不一致，无漂移 |
| `row_type_audit.py --check` | exit 0：3 条基线候选，无漂移 |
| `node scripts/check-docs-integrity.mjs` | 见任务回执 |

## 六、改动文件

- `oa4rust/backend/crates/auth/src/safe_logout.rs`（修复 + 测试）
- `oa4rust/backend/crates/auth/src/qiyeweixin.rs`（warn 日志）
- `oa4rust/backend/crates/auth/src/lib.rs`（warn 日志）
