# 审批超时提醒最小切片：可注入时钟 + 幂等键 + 只读出口（t383）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 性质：最小可证伪切片，不做完整规则引擎、不发通知、不改既有审批语义。

## 1. 取证结论（动手前）

### 1.1 任务表的时间/状态字段

| 事实 | file:line |
|---|---|
| 新栈 `x_task`：`id, title, work, activity, person, start_time, end_time, task_status, create_time, deleted_at`；后续迁移又加了 `due_time` 等可空列 | `oa4rust/backend/migrations/020_create_processplatform_tables.sql:17-29`；`due_time` 出现在 `crates/processplatform_assemble_surface/src/task.rs:315` |
| 旧快照 `pp_c_task`：`xid, xjob, xtitle, xstartTime, xexpireTime, xcreateTime, xupdateTime ...` 全是 TEXT，**没有状态列** | `oa4rust/backend/migrations/032_create_assemble_control_tables.sql:529-560` |
| 「待我处理」列表读的是 `x_task`：`task_status IN ('active','pending','processing') AND person = 会话人` | `oa4rust/backend/crates/processplatform_assemble_surface/src/task.rs:312-322` |
| `due_time` 只有读点（`task.rs:315`、`dto/task.rs:119/145`、`service_processing/src/lib.rs:1820`），**没有写入者** | 全仓 `due_time` 搜索结果 |

**超时判据**：`COALESCE(x_task.start_time, x_task.create_time)`。
- `start_time` = 进入当前节点的时间（更接近「审批挂了多久」），缺失时回退 `create_time`（行创建时间）。
- 不用 `due_time`：无写入者，现网恒为 NULL，拿它当判据会永远不超时（假绿）。
- 业务日（Asia/Shanghai）只用于展示；**幂等键用绝对 deadline**（见 §2）。

### 1.2 全仓是否已有 SLA/超时/提醒机制

`grep -i sla|overdue|deadline|remind|reminder|timeout`（crates/**/*.rs，排除生成测试）共 39 处命中，逐条看全是**基础设施超时**，没有任何审批 SLA/提醒：
- `shared_db`：连接池/statement timeout（`crates/shared_db/src/lib.rs:194-203`、`db/mod.rs:289-290`）
- `shared_http`：优雅关闭、就绪探针（`crates/shared_http/src/graceful.rs:42-62`、`router.rs:66`）
- `realtime`：WebSocket 心跳超时（`crates/realtime/src/lib.rs:356`）
- `ldap`：连接超时（`crates/ldap/src/lib.rs:89`）

结论：**没有既有机制可接入**，本切片是新增，不是重复造。

### 1.3 通知出口现状

已有 WebSocket 实时通道：`RealtimeManager`、`ws_handler`、`ws_room_handler`、`ws_route`
（`oa4rust/backend/crates/realtime/src/lib.rs:199,527,538,562`）。
本切片**只产出待提醒事件列表**，不接入发送（理由：任务要求最小切片，且发送涉及在线状态/离线补偿，应另立任务）。

## 2. 实现

新增 `oa4rust/backend/crates/processplatform_assemble_surface/src/approval_sla.rs`：

- `approval_overdue(now, sla, tasks) -> Vec<OverdueApproval>`：**纯函数**，`now` 由参数注入，函数内部不取时钟。
  判据 `now > deadline` 才算超时；`now == deadline`（恰好 SLA）**不算**。
- `approval_overdue_key(task_id, deadline) = "approval-overdue:<task_id>:<deadline unix 秒>"`：
  同一任务同一超时窗口重复调用结果相同；用 deadline 而非业务日，跨 Asia/Shanghai 日界不会把同一窗口拆成两个键；任务重新指派（arrived_at 变）→ deadline 变 → 新键。
- `approval_overdue_list`：`GET /processplatform/assemble/surface/approval/overdue/list` 只读出口。
  鉴权：`u4_require_session`（会话）+ `u2_require_admin`（与 attachment/snap/serialnumber 的后台读同一模式），**非匿名**。
  时钟只在 handler 边界取一次（`Utc::now()`），判定函数不内嵌。
  SLA：`DEFAULT_APPROVAL_SLA_HOURS = 24`（占位值，调用方传入，未做成配置）。

## 3. RED → GREEN 原文

RED（把 `pub fn approval_overdue(` 临时改名，证明测试真的依赖它）：

```
error[E0425]: cannot find function `approval_overdue` in this scope
   --> crates\processplatform_assemble_surface\src\approval_sla.rs:120:9
error[E0425]: cannot find function `approval_overdue` in this scope
   --> crates\processplatform_assemble_surface\src\approval_sla.rs:150:22
error: could not compile `processplatform_assemble_surface` (lib) due to 1 previous error
```

GREEN（还原后；Windows 上 printpdf 的 GNU ld export ordinal 上限导致无法本地链接，按仓库既有约定在 rust:1.100-bookworm 容器内跑）：

```
running 3 tests
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 786 filtered out
```

三条测试名（`cargo test ... approval_overdue` 过滤命中）：
`approval_overdue_three_state_boundaries`（未超时 / 恰好 SLA / 超 1 秒）、
`approval_overdue_idempotency_key_is_stable`（重复调用与重复输入同键、窗口变则键变）、
`approval_overdue_sorted_by_task_id`。

## 4. 验证命令与退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `cargo +1.100.1 check -p processplatform_assemble_surface --all-targets` | 0 | `Finished dev profile ... in 17.55s` |
| `cargo +1.100.1 fmt --check` | 0 | 无 Diff |
| 容器内 `cargo test -p processplatform_assemble_surface approval_overdue` | 0 | 3 passed |
| `python scripts/field_inventory_snapshot.py --check` | 0 | 见 §5（快照已 --write） |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 5. 生成物影响（如实记录）

新路由 + 新 handler 会让多份生成物漂移：
- `oa4rust/backend/scripts/field_inventory.snapshot.json`：已 `--write`（handlers 692→693、selects 546→547、unparsed 155→157：新增 `approval_overdue_list` 与两个纯函数 `approval_overdue`/`approval_overdue_key`）。该文件不在任务 In scope 内，但它是派生快照，不更新 CI 必红。
- 未重生成（超出 In scope，需 captain 侧统一跑）：`crates/openapi/src/lib.rs`、`crates/mcp_server/src/generated_routes.rs`、`crates/parity/src/generated_tests.rs`、`crates/processplatform_assemble_surface/src/tests_generated.rs`（新路由会各多一条）。

## 6. 未做的部分与理由

- **通知发送**（WebSocket 推送 / 站内信）：需在线状态与离线补偿设计，另立任务。
- **完整规则引擎**（多级 SLA、按应用/流程覆写、升级链）：任务明确只做最小切片。
- **SLA 配置化**：24h 是占位常量，未进 config；接入前应先定口径。
- **前端/移动端**：任务边界明确不改。
