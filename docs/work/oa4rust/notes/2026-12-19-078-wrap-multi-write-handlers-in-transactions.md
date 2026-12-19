# 4 个顺序多写 handler 包事务（t625）

- 日期：2026-12-20
- 来源：`docs/work/oa4rust/notes/2026-12-19-076-cancellation-safety-audit.md`、`2026-12-19-077-multi-write-handlers.md`
- 范围：`processplatform_service_processing/src/{lib.rs,u2.rs}`、`message_assemble_communicate/src/lib.rs`、`personal_extend/src/personal.rs`、`processplatform_service_processing/src/security_gate_tests.rs`

## 1. 四个 handler 都改为单事务

| handler | 位置 | 事务范围 |
|---|---|---|
| `workcompleted_flag_merge` | processing `lib.rs` | 读 id1 → `UPDATE x_workcompleted SET work_id` (id2) → `DELETE x_workcompleted` (id2) → commit |
| `dict_edit` | processing `u2.rs` | `INSERT … ON CONFLICT DO NOTHING` → `UPDATE name` → `UPDATE data` → 回读 → commit |
| `connector_create` | message `lib.rs` | `INSERT x_message_instant` → 读 consumer → 循环 `INSERT x_message` → commit |
| `save_signature` | personal_extend `personal.rs` | 签名 upsert → `x_custom` 桥接 upsert → commit |

语义与返回值不变（提交后才返回；失败时 `AppError` 照旧上浮）。**没有引入新的锁顺序**：每条语句的先后与原实现一致，只是从 autocommit 变成同一事务。

## 2. 测试（失败注入）

新增 `security_gate_tests::ppsvc_workcompleted_merge_is_atomic`：
- 造 x_work + 两条 x_workcompleted（同属主）；
- 用 `BEFORE DELETE` 触发器让**第二步 DELETE 必然失败**（只针对 id2；测试开头 `DROP … IF EXISTS` 保证可重跑）；
- 调真实 handler，断言返回 `Err`，且 id2 的 `work_id` **未被改写**（第一步已回滚）；
- 清理触发器/函数/行。

GREEN：`ppsvc_workcompleted_merge_is_atomic ... ok`；本 crate 全套带库 `--ignored`：`test result: ok. 25 passed; 0 failed`。

**注入反证**（把该函数还原成 HEAD 的 pre-fix 版本 = autocommit，随后按 SHA256 还原一致）：

```
assertion `left == right` failed: 第二步失败时第一步必须回滚（不得改写 id2 的 work_id）
  left: "w625-…"
 right: "w625-b-…"
test result: FAILED. 0 passed; 1 failed
```

## 3. 其它带库测试

- `personal_extend`：只有 `test_router_builds` 一条 `#[ignore]`，其 ignore 理由就是「requires tokio runtime for SessionManager」，在 `--ignored` 强行跑时按设计失败（`shared_http/src/session.rs` 的 `tokio::spawn` 无运行时）。与本次改动无关。
- `message_assemble_communicate`：`--ignored` 下 0 条。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| 容器内 `cargo test -p processplatform_service_processing --lib -- --ignored`（一次性 PG） | 0（25 passed） |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git add/commit/push；一次性 PG 已删除。
