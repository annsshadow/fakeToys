# t950 oa4rust Rust 吞错误审计（写路径与数据一致性）

日期：2026-12-21
任务：t950（attempt 2）
范围：`oa4rust/backend` 全部 `.rs`，只看生产代码（排除 `tests/`、`*_test.rs`、`tests*.rs`、`.tmp-*`），共 1025 个文件。

## 一、检索模式与计数（生产代码）

| 模式 | 命中数 | 判定 |
| --- | --- | --- |
| `let _ =` | 127 | 逐条判定，见下表 |
| `#[allow(unused_must_use)]` / `unused_must_use` | 0 | 无 |
| `.ok()` | 213 | 逐条过滤，见下 |
| `unwrap_or_default()` | 3976 | 绝大多数是 `Option`/集合/字符串默认值 |
| `if let Ok(` | 57 | 逐条判定 |
| `tokio::spawn` | 17 | 逐个检查闭包内错误处理 |
| `.commit()` | 87 | 全部检查是否被忽略 |

## 二、判定表

### A. `let _ =`（127 条）

非候选（可接受）：

- 变量/元组占位抑制（`let _ = pool;`、`let _ = result;`、`let _ = empty;`、`let _ = body;` 等）：值为已用或有意不用的绑定，不是丢弃 `Result`。
- 紧邻 `.map_err(..)?` 之后丢弃值：如 `cms_assemble_control/src/lib.rs:11052,11135`（`let _ = tx.execute(...).await.map_err(..)?;`），错误已传播。
- 通道/连接关闭类 best-effort：`realtime/src/lib.rs:241,250`（mpsc send，接收端已断）、`:400`（ws Close）、`:461` 等（presence 推送）、`shared_http/src/graceful.rs:47`（shutdown notify）。
- 清理/诊断：`personal_extend/src/avatar.rs:137`（删临时文件）、`shared_db/src/storage.rs` 测试段、`search/src/lib.rs:337/465/675`（测试清理）、`src/main.rs:484`（测试临时目录）。
- 一次性初始化/外部副作用：`auth/src/mpweixin.rs:87`（`OnceLock::set`）、`auth/src/oidc.rs:402/441`（测试建/删数据）、`sms/src/lib.rs:293`（测试）、`auth/src/lib.rs:262`（登录时等耗 dummy 校验，结果无意义）。
- 测试代码（`security_gate_tests*`、`tests_*`、`t210_*`、`tests_u2*` 等）：省略。

候选（失败被静默、仍以成功返回）：

| 位置 | 操作 | 判定 |
| --- | --- | --- |
| `shared_http/src/session.rs:276` | `INSERT auth_session`（persist_to_db） | PG 是内存会话的持久化镜像，文件内已注明 best-effort（`session.rs:1487` 的既有测试钉住契约）；但写失败零信号，注释本身记录了「WrongType 曾被吞、会话从未写进 PG」的历史事故 |
| `shared_http/src/session.rs:496` | `DELETE auth_session`（remove_session） | 同上；PG 行残留意味着多实例/重启后登出可能不生效 |
| `auth/src/safe_logout.rs:35` | `INSERT auth_token_threshold` | 该端点的全部语义（全端登出、旧 token 失效）依赖此写；失败仍返回 `"all sessions invalidated"` |
| `auth/src/qiyeweixin.rs:280` | `UPDATE auth_person`（企业微信登录同步资料） | 资料更新失败仍登录成功，写丢失 |
| `auth/src/lib.rs:348` | `UPDATE auth_person SET password_hash`（rehash） | 仅是哈希升级优化，登录正确性不受影响，属可接受的 best-effort |

### B. `.ok()`（213 条）

逐条过滤后，生产代码中把 `Result` 作为语句丢弃的只有：

- `calendar_assemble_control/src/lib.rs:37`、`component_assemble_control/src/lib.rs:59`：配置行读取失败 → 走默认配置（读回退，可接受，缺失行与 DB 故障都退化为默认值）。
- `ldap/src/lib.rs:140`、`ldap/src/sync.rs:229`：`ldap.unbind().await.ok()`（连接关闭，可接受）。
- `mcp_server/src/main.rs:23`、`src/main.rs:66`、`shared_db/src/db/mod.rs:180`：`dotenv().ok()`（可接受）。
- 其余为环境变量读取（`std::env::var(..).ok()`）、测试清理（`migrate.rs`、`rbac.rs` 测试段）。

### C. `unwrap_or_default()`（3976 条）

- 绝大多数作用于 `Option`、`Vec`、`String`、数字默认值。
- 全仓检索 `.await.unwrap_or_default()` / DB 调用后 `unwrap_or_default()`：**0 命中**，即没有把数据库错误的 `Result` 默认成空值/0 的站点。

### D. `if let Ok(`（57 条）

- 锁中毒：`auth/bind.rs:62/71`、`auth/lib.rs:644/653/729/737`、`auth/password.rs:90`、`auth/sms.rs:47/56`、`captcha_store/*`、`calendar/src/tests.rs` 等 → 内存缓存，跳过可接受。
- 解析/可选字段回退：`organization_assemble_express/src/lib.rs:96`、`mcp_server/src/main.rs:111`、`shared_db/src/db/mod.rs:114/119`、`cms_assemble_control/src/lib.rs:4988`、`:8135`、`cms_assemble_control/src/queryview_u4.rs:160`、`u2_render.rs:206/290`、`u2_support.rs:346`、`realtime/src/lib.rs:334/366/476`、`shared_http/src/middleware/security.rs:44/57/370` 等 → 有明确回退语义。
- 权限查询失败 **fail-closed**：`correlation_service_processing/src/u2.rs:474/491`（查询失败时 `readable` 保持 false，拒绝访问）、`signature/src/lib.rs:335`（`signature_valid` 保持 false）。
- **候选并已修**：`processplatform_service_processing/src/lib.rs` 的 `cancel_timer`（原 `:5071`）——取连接/查询失败时跳过归属校验，随后照常取消定时任务（DB 故障即鉴权旁路）。

### E. `tokio::spawn`（17 条）

- 生产 9 处：`auth/mpweixin.rs:93`（发送结果 log）、`ldap/sync.rs:325`（超时与 Err 均 warn）、`processplatform_service_processing/src/lib.rs:4832`（审批超时 tick 失败 warn）、`maintenance.rs:29`（逐条 warn）、`routes.rs:32`（restore 失败 error）、`shared_db/src/db/mod.rs:871`（测试）、`shared_http/src/rate_limit.rs:95`（纯内存清理）、`session.rs:126`（清理）、`:138`（t618 后 `scan_threshold_once` 的 Err 已 warn）。
- 无「失败当成功」的丢弃。

### F. `.commit()`（87 条）

全部带 `?`、`unwrap`/`expect` 或 `map_err`。`message_assemble_communicate/src/lib.rs:2808` 的 `tx.commit()` 的 `?` 在下一行（`:2810`），人工确认已传播。

### G. 其它

- `let _ = ... .await` 之外的写路径事务：`cms_assemble_control/src/lib.rs:11056/11139` 等均 `tx.commit().await?`。

## 三、修复（最小面）

文件：`oa4rust/backend/crates/processplatform_service_processing/src/lib.rs`（`cancel_timer`，约 :5063-5094）

修前：

```rust
if let Ok(client) = pool.get().await {
    if let Ok(Some(row)) = client.query_opt(..).await {
        let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
        u4_require_actor(&pool.0, &session, &creator).await?;
    }
}
timer.cancel(&job_id).await?;
```

修后：

```rust
let client = shared::db::acquire(&pool).await?;
if let Some(row) = client
    .query_opt(..)
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
{
    let creator: String = row.get::<_, Option<String>>("creator").unwrap_or_default();
    u4_require_actor(&pool.0, &session, &creator).await?;
}
timer.cancel(&job_id).await?;
```

保留语义：job 不存在（`query_opt` → `None`）仍是幂等跳过；只有 DB 故障不再被当作「无需校验」。

测试：新增 `crates/processplatform_service_processing/src/cancel_timer_error_tests.rs`
（`cancel_timer_propagates_ownership_lookup_failure`），用 `127.0.0.1:1` 无人监听的池 + 不接池的 `TimerRegistry`（内存取消失败不了），断言 `cancel_timer` 返回 `Err`。

## 四、注入反证

- 把修复块还原为修前的 `if let Ok(..)` 嵌套写法 → 测试精确 FAIL
  （`cancel_timer_propagates_ownership_lookup_failure ... FAILED`，panic 于测试断言）。
- 还原后 `crates/processplatform_service_processing/src/lib.rs` SHA256
  = `9D9148E07AE61D17B971F22EE1FC99E55B71A377BB1A3FC588803447A4A3C949`，与修后基线一致；测试重新 PASS。

## 五、门禁

| 门禁 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | exit 0（无输出） |
| `cargo check --workspace --all-targets` | exit 0（Finished dev profile，32.15s） |
| `cargo test -p processplatform_service_processing` | 278 passed / 8 failed / 27 ignored：8 项失败均为**需要真实 PostgreSQL** 的既有测试（`t210_null_row_tests` 与 `u2::security_gate_tests` 的连接建立处 panic；本机 `localhost:55571` 无库），与本次改动无关；新增的 `cancel_timer_propagates_ownership_lookup_failure` 通过 |
| `field_inventory_snapshot.py --check` | exit 0：`field-inventory: OK (handlers=685, selects=539, serialized_keys=81, unbacked_keys=97, unused_columns=46, unparsed=174)` |
| `entity_nullability_audit.py --check` | exit 0：3 条基线不一致，无漂移 |
| `row_type_audit.py --check` | exit 0：3 条基线候选（均定性误报） |
| `check_openapi_up_to_date.py` / `check_generated_artifacts_up_to_date.py` / `check_generated_tests_up_to_date.py` / `check_migration_order.py` | 均 exit 0 |
| `node scripts/check-docs-integrity.mjs` | exit 0：失效 0，tracked 7714 |

## 六、未修候选的处置建议

`session.rs:276/496`、`safe_logout.rs:35`、`qiyeweixin.rs:280` 都属于「写失败零信号」。其中 `safe_logout` 与 `qiyeweixin` 是把失败当成功返回，建议后续改为传播错误或至少 `tracing::error!`；`persist_to_db`/`remove_session` 已有 best-effort 契约测试，若要改需同时调整契约（本次不改，避免既有对外行为变化）。
