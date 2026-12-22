# 审批自动化地基：x_automation_outbox + 幂等入队（t969）

- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 设计：docs/work/oa4rust/notes/2026-12-21-t954-approval-automation-design.md（本单只做地基第一批：不接路由、不发网络请求、不写 worker）

## 1. 迁移

- `migrations/125_automation_outbox.sql`（当前最大编号 124，故取 125）+ `125_automation_outbox_rollback.sql`。
- 表 `x_automation_outbox`：id BIGSERIAL PK、rule_id、event_type、event_key **UNIQUE**、payload jsonb、status（CHECK pending|delivered|failed，默认 pending）、attempts、next_attempt_at、lease_until、created_at、updated_at；索引 `idx_automation_outbox_claim (status, next_attempt_at)`。
- 在一次性 PG16 上应用全部 125 个前向迁移后 `\d x_automation_outbox` 核对：列、默认值、`x_automation_outbox_event_key_key` UNIQUE 与 claim 索引都存在。

## 2. 入队函数（事务内）

`processplatform_service_processing/src/approval_automation.rs`：

```rust
pub async fn enqueue_automation_event(
    client: &impl deadpool_postgres::GenericClient,
    rule_id: &str, event_type: &str, event_key: &str, payload: &serde_json::Value,
) -> Result<bool, AppError>
```

- `INSERT ... ON CONFLICT (event_key) DO NOTHING`，返回 `inserted > 0`（是否新入队）。
- `event_key` 用已有的 `automation_key(rule_id, event)`（`automation:<rule>:<event>:<task_id>`）。
- 没有改任何现有 handler。

## 3. 带库测试（`outbox_tests::outbox_enqueue_is_idempotent`，#[ignore]）

一次性 PG16（全量迁移）上实跑：

```
test approval_automation::outbox_tests::outbox_enqueue_is_idempotent ... ok
test result: ok. 1 passed; 0 failed
```

覆盖：同键两次只入队一次、不同键两次入队两次、payload 原样、status 初始 pending。

## 4. 注入反证

去掉 `ON CONFLICT (event_key) DO NOTHING`：

```
test ... outbox_enqueue_is_idempotent ... FAILED
duplicate key value violates unique constraint "x_automation_outbox_event_key_key"
  Key (event_key)=(automation:t969-test:task_completed:t-1) already exists.
```

`approval_automation.rs` SHA256 还原一致，复跑 1 passed。

## 5. 门禁

| 命令 | 退出码 | 结果 |
|---|---|---|
| `cargo fmt --check` | 0 | |
| `cargo check --workspace --all-targets` | 0 | 55.41s |
| 目标 crate 带库测试（outbox） | 0 | 1 passed |
| surface snapshot --check | 0 | 685/539/81/97/46/174 |
| mcp snapshot --check | 0 | |
| cms snapshot --check | **1** | `list_from_table_filtered: unbacked_keys -[data]` —— **不是本单引起**：本单没改 cms 源码，这是工作树里其他成员的并行改动（git status 见 oa4rust/backend/crates/cms_assemble_control 的未提交改动） |
| row_type_audit --check | 0 | 无漂移 |
| docs-integrity | 0 | |
