# 审批超时提醒最小切片（t765）· 部分完成

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 依据：docs/work/oa4rust/audits/2026-12-20-004-approval-event-automation-recon.md（t764）
- 范围：`processplatform_service_processing/src/approval_automation.rs` + 本 note。

## 1. 已完成

| 项 | 结果 |
|---|---|
| `plan_timeout_tick(now, sla, tasks)`（纯函数） | 先跳过无负责人的任务（否则 validate_target 整批失败），再复用 `plan_timeout_reminders`（可注入时钟 + 幂等键 task_id+deadline） |
| `run_timeout_tick(client, now, sla)` | 读 `x_task` 待办（`deleted_at IS NULL AND task_status IN (...)`，`COALESCE(start_time, create_time)`）→ `plan_timeout_tick` → `deliver_in_app_messages`（`x_message_instant` + `ON CONFLICT DO NOTHING`） |
| 单元测试（4 条，全绿） | 恰好到点不算；+1s 恰好一条且重放同键、MemorySink 第二次投递 0；同一窗口再推进不重复；无负责人任务被跳过且不报错 |
| 注入反证 ① | 边界 `now <= deadline` 改 `<` → `exactly_at_deadline_is_not_overdue` 红；还原 SHA 一致 |
| 注入反证 ② | 消息 id 改为含当前纳秒 → `one_second_after_deadline_replays_once` 红（`assertion left == right failed: 重放必须得到同一幂等键/消息 id`）；还原 SHA 一致 |
| 门禁 | `cargo fmt --check` = 0；`check -p ... --all-targets` = 0；`clippy -p ... --all-targets -- -D warnings` = 0；`test -p ... --lib timeout_tick` = 0（4 passed） |

## 2. 未完成（需下一轮）

1. **TimerRegistry 接线**：尝试在 `start_background_with_interval`（`lib.rs:4793-4806`）的 ticker 里调用 `run_timeout_tick`，但 `pool.get()` 返回的连接类型与 `deadpool_postgres::GenericClient` 口径对不上（`ClientWrapper`/`tokio_postgres::Client` 均不满足该 trait，`Object` 传入也被判类型不符）。需要先读 `shared::db` 的 `acquire`/`Pool` 实际类型再接线。当前已回退，crate 保持可编译。
2. **带库测试**：`run_timeout_tick` 的真实 PG 往返（同 tick 跑两遍只新增一行）未写。
3. **advisory lock**：没有多实例并发的证据，按任务「有证据才加」未加。
4. SLA/频率：暂为参数 + TODO（产品口径未定）。

## 3. 门禁

| 命令 | 退出码 |
|---|---|
| `cargo fmt --check` | 0 |
| `cargo check -p processplatform_service_processing --all-targets` | 0 |
| `cargo clippy -p processplatform_service_processing --all-targets -- -D warnings` | 0 |
| `cargo test -p processplatform_service_processing --lib timeout_tick` | 0（4 passed） |
| `node scripts/check-docs-integrity.mjs` | 0 |


## 追加（t769 attempt 2）

### 已接上 TimerRegistry

- 根因：`approval_automation.rs` 里的 `Duration` 是 **chrono::Duration**（文件顶部 `use chrono::{... Duration ...}`），而 t765 的 ticker 传的是 `std::time::Duration` → E0308。
- 修法：ticker（`crates/processplatform_service_processing/src/lib.rs` 的 `start_background_with_interval`）内构造 `chrono::Duration::seconds(sla_secs)`，并 `pool.get()` 得到连接后直接 `&client` 传给 `run_timeout_tick`（`deadpool_postgres::Object` 满足 `GenericClient`）。
- SLA：`APPROVAL_TIMEOUT_SLA_SECONDS`，默认 24h，**仍是 TODO 占位**（产品口径未定）。
- 验证：`cargo check -p processplatform_service_processing --all-targets` = 0；`cargo clippy -p ... --all-targets -- -D warnings` = 0；`cargo fmt --check` = 0；`cargo test -p ... --lib timeout_tick` = 0（4 passed）。

### 仍未做

1. **触发 B**（`task_complete`/`task_reject` 成功后立即跑一次 tick）：未接。需要在 handler 事务提交后拿到池连接再调用，避免在事务里做额外扫描。
2. **带库幂等测试**（一次性 PG16：同一 tick 跑两遍只新增一行 `x_message_instant`）：未写。
3. advisory lock：无多实例并发证据，未加（符合任务口径）。
4. 接线本身没有测试覆盖（ticker 是后台循环），本轮的注入反证仍然只覆盖规划层（边界与幂等键），已在 t765 note 记录。
