# 自动化规则只读列表改读数据库（t986）

- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 范围：`processplatform_service_processing/src/approval_automation.rs` + 重新生成的产物 + 本 note。

## 1. 取证：静态表与进程内开关的全部引用

| 位置 | 引用 |
|---|---|
| `approval_automation.rs:8` | 模块注释（旧选型说明） |
| `:40` | `pub const AUTOMATION_RULES`（静态表） |
| `:47` | `static AUTOMATION_ENABLED: AtomicBool` |
| `:49-54` | `automation_enabled()` / `set_automation_enabled()` |
| `:281`、`:296` | 列表 handler（读静态表 + 开关） |
| `:304-317` | 开关 setter |
| 测试 `:681-682`、`:756` | `plan_actions(..., AUTOMATION_RULES)` |

**worker 不读开关**（`automation_outbox.rs` 里没有引用）⇒ 开关只是管理面展示 + setter。

## 2. 改动

`automation_rules_list` 改为读数据库 `x_automation_rule`：
- 可选 query：`enabled=true`（只看启用）、`limit`（1..=200，默认 50）、`offset`（默认 0）；
- SQL：`SELECT id, name, enabled, event_type, action_type, action_config FROM x_automation_rule WHERE ($1::bool IS FALSE OR enabled = true) ORDER BY id LIMIT $2 OFFSET $3`；
- 外层 JSON 键不变：`{enabled, rules}`；
- 每条规则：`{id, name, enabled, event, action, action_config}`。`event`/`action` 沿用旧的 `event_type`/`action_type` 语义（旧键名就叫 event/action），**新增** `name`/`enabled`/`action_config` ⇒ 属明确演进（只增不删）。admin 前端尚未消费新键，已在 note 记录。

**未删的**：进程内开关（热开关，仅管理面用）与静态表（`plan_actions` 的单测仍用）。理由已写在此处：worker 不读开关，但删它需要同步改 routes/tests_generated，超出本单范围。

## 3. 测试

- 不带库（`rule_write_tests`）：5 passed，含 `list_rejects_non_admin`（不可用库时 is_admin fail-closed → 403）。
- 带库（一次性 PG16 + 126 迁移）：
  ```
  list_filters_enabled_rules ... ok   （建 2 条、禁用 1 → enabled=true 只回 1 条）
  rule_crud_roundtrip        ... ok
  test result: ok. 2 passed
  ```

## 4. 注入反证

把 `WHERE ($1::bool IS FALSE OR enabled = true)` 改成 `... OR true)`：

```
test ... list_filters_enabled_rules ... FAILED
assertion `left == right` failed: 禁用规则不得出现
```

文件 SHA256 还原一致（restore=True），复跑 1 passed。

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| `cargo fmt --check` | 0 |
| `cargo check --workspace --all-targets` | 0（36.06s） |
| 目标 crate 带库测试 | 0（2 passed） |
| `check_openapi_up_to_date.py` | 0（重生成后） |
| `check_generated_artifacts_up_to_date.py` | 0（重生成后） |
| `check_generated_tests_up_to_date.py` | 0（66 产物 / 1874 tokio 测试） |
| surface / mcp snapshot --check | 0 / 0 |
| row_type_audit --check | 0 |
| docs-integrity | 0 |
| cms snapshot --check | 未重跑（此前已确认是他人已提交变更导致的陈旧，非本单） |
