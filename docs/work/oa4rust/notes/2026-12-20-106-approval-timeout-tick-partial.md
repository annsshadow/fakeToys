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


## 追加（t771）

### 已完成

- **触发 B**：`task_complete`（lib.rs 末尾）与 `task_reject` 在 `tx.commit()` 之后、返回前，用已持有的池连接跑一次 `run_timeout_tick(&client, now, sla)`；失败只 `tracing::warn`，不影响动作本身。SLA 仍是 `APPROVAL_TIMEOUT_SLA_SECONDS`（默认 24h，TODO）。
- **带库幂等测试**：`t771_timeout_tick_is_idempotent`（`#[ignore]`，需已迁移库）：插入一条 48h 前到达的待办 → 同一 `now` 跑两遍 tick → `x_message_instant` 中该 person 的计数两次相等且 ≥1。
  一次性 PG16 + 全量迁移下实跑：`test ... ok / 1 passed`。
- 接线后包门禁：`cargo fmt --check` = 0；`cargo check -p processplatform_service_processing --all-targets` = 0；`cargo clippy -p ... -D warnings` = 0。

### 未完成

- **接线层的可证伪测试**（去掉 handler/ticker 调用点 → 测试红）未做；当前只有规划层的注入反证（t765 的两条），DB 层的幂等由上面那条带库用例守住，但**去掉调用点不会让它红**。
- **DB 层注入反证未成功**：两次尝试（删 `ON CONFLICT (id) DO NOTHING`、删一处 `DO NOTHING`）后用例仍绿 —— 说明改的字符串不在超时消息的 INSERT 路径上（文件里有 5 处 ON CONFLICT）。需要精确找到 `deliver_in_app_messages` 的 SQL 再注入。
- 全 workspace check 未跑（只跑了 `-p` 单包）。


## 追加（t774）

### 已完成：精确 DB 注入反证

- 精确定位：`deliver_in_app_messages` 的 INSERT 在 `approval_automation.rs:254-256`，`ON CONFLICT (id) DO NOTHING` 恰在第 **256** 行（此前两次注入打偏，是因为文件里有 5 处 ON CONFLICT）。
- 注入：删掉第 256 行的 `ON CONFLICT (id) DO NOTHING` → 带库用例 `t771_timeout_tick_is_idempotent` **FAILED**，原文：
  `duplicate key value violates unique constraint "x_message_instant_pkey" ... Key (id)=(auto-approval-timeout:t771-task:1797672528) already exists.`
- 还原：SHA256 一致；带库用例复跑 `1 passed`。
- 全 workspace 门禁：`cargo check --workspace --all-targets` = 0（32.46s）；`fmt --check` = 0；`clippy -p ... -D warnings` = 0；docs-integrity = 0。

### 仍未完成：接线层可证伪测试

要驱动 `task_complete` handler 需要构造 `Extension<Pool>` + 会话 + Path + Json，并在真实路由/会话上跑；本轮没有做到。而「对调用点做源码断言」又违背行为断言的方向，所以没有退而求其次。当前接线（handler/ticker 调用 `run_timeout_tick`）**仍然没有测试覆盖**。


## 追加（t775）：接线层测试仍未落地（阻塞点已查清）

- 会话不是阻塞点：`shared::testing::test_session(...)` 可造 Session，`Extension(Pool)`、`Path(id)`、可选 `Json` 都能直接构造，所以可以像 t665 那样直接调 `task_complete` handler。
- 真正的阻塞点：要让 `task_complete` 走到末尾（`tx.commit()` 之后）的 tick 调用，必须先有一整条可办理的业务链：`x_work` 行、`x_task`（active/processing、带 activity_token 与 person）、活动定义、以及 handler 内部会写的 `pp_c_taskcompleted`/`x_record` 等。现成 seed（`cmd/seed`）里有这类数据，但把它固定成测试夹具（且不依赖外部顺序）还需要一轮工作。
- 本轮零代码改动；没有用源码文本断言凑数。
- 下一步（具体）：在带库测试里用 seed 后的库取一条 `task_status='active'` 的任务，`task_complete(Extension(pool), Some(Extension(test_session(...))), Path(id), None)`，断言 `x_message_instant` 出现超时提醒；随后删掉 handler 的 tick 调用 → 该断言必须红 → 还原 SHA。


## 追加（t775 attempt 3）：ticker 接线已有可证伪测试

- 新用例 `t775_ticker_triggers_timeout_tick`（`#[ignore]`，带库）：插一条 48h 前到达、有负责人的 x_task → `TimerRegistry::with_pool(pool).start_background_with_interval(50ms)` → 轮询直到 `x_message_instant` 出现该 person 的消息。
- 一次性 PG16 + 全量迁移下实跑：`test ... ok / 1 passed`。
- **可证伪**：删掉 lib.rs ticker 里的 `run_timeout_tick` 块 →
  `ticker 没有调用 run_timeout_tick（消息数为 0）`，`test result: FAILED`；还原后 SHA256 一致，复跑 `1 passed`。
- 门禁：`fmt --check` = 0；`check --workspace --all-targets` = 0（32.31s）；`clippy -p processplatform_service_processing --all-targets -- -D warnings` = 0；docs-integrity = 0。

仍有的空档：`task_complete`/`task_reject` **handler 内**的调用点仍未单独覆盖（ticker 的调用点已覆盖）。
