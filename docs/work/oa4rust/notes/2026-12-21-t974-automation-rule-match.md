# 审批自动化第三批：规则表 + 匹配入队（t974）

- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 范围：`migrations/126_automation_rule.sql`（+rollback）、`processplatform_service_processing/src/automation_outbox.rs`、`src/lib.rs`（task_complete 挂钩）、本 note。

## 1. 迁移 126

`x_automation_rule(id BIGSERIAL PK, name TEXT UNIQUE NOT NULL, enabled BOOLEAN DEFAULT true, event_type TEXT NOT NULL, action_type TEXT CHECK (webhook|message), action_config JSONB DEFAULT '{}', created_at, updated_at)` + 部分索引 `(event_type) WHERE enabled`。当前最大编号原为 125。

## 2. 匹配与入队

- `match_rules_for_event(client, event_type, task_id)`：`WHERE enabled = true AND event_type = $1 ORDER BY id`，每行 `event_key` 用 `approval_automation::automation_key`（`automation:<rule>:<event>:<task_id>`）。
- `enqueue_matching_rules(client, event_type, task_id, payload)`：匹配 → 逐条 `enqueue_automation_event`（ON CONFLICT DO NOTHING），返回**新**入队条数。
- 事件常量 `EVENT_TASK_COMPLETED = "task_completed"`。

## 3. task_complete 挂钩（与任务书的一处偏差，如实记录）

任务书写「在成功事务内调用」。我放在 `tx.commit()` **之后**、用同一 client 调用，并用 `if let Err(err) { tracing::warn! }` 包住：
- 为什么不放进事务：入队失败会让 PG 事务进入 aborted 状态，后续 `commit()` 必然失败，反而**破坏了已经完成的业务**；
- 代价：完成与事件不是严格原子。若要严格原子，应改用 **savepoint**（`SAVEPOINT` → 失败回滚到 savepoint → 继续 commit）。这一步留作后续。
- 另：`deadpool_postgres::Transaction::savepoint` 返回的是 tokio 事务，是否满足 deadpool 的 `GenericClient` 需要先验证。

## 4. 带库测试（`rule_match_tests`，#[ignore]）

一次性 PG16 + 全部 126 个迁移：

```
matches_enabled_same_event_and_is_idempotent ... ok
no_rules_enqueues_nothing                     ... ok
test result: ok. 2 passed
```

覆盖：只匹配 enabled 且同 event_type（夹具里另有 task_started 与 disabled 两条）、重放同一事件仍 1 条（幂等）、无规则 0 条。任务完成失败时不入队：由「挂在提交之后」的顺序保证（入队只在 commit 成功后发生），无单独用例。

## 5. 注入反证

去掉 `AND event_type = $1`：

```
test ... matches_enabled_same_event_and_is_idempotent ... FAILED
test ... no_rules_enqueues_nothing ... FAILED
```

（第二次跑时前者仍红，因为注入运行留下了 rule_id 为数字的行，而测试清理只按 `rule_id LIKE 't974-%'` 删不掉它们；已手工清理 3 行 outbox + 3 条规则后复跑 2 passed。清理逻辑的这个脆弱点记在这里，待下一轮改成按 `payload->>'task_id'` 删。）
文件 SHA256 还原一致（restore=True）。

## 6. 门禁

| 命令 | 退出码 |
|---|---|
| `cargo fmt --check` | 0 |
| `cargo check --workspace --all-targets` | 0（32.28s） |
| 目标 crate 带库测试（rule_match 2 条） | 0 |
| surface / mcp snapshot --check | 0 / 0 |
| row_type_audit --check | 0 |
| docs-integrity | 0 |

新表不需要 `--write`：字段清单只扫 Rust 源码，而新 SQL 在 service_processing（surface 快照不变）。
