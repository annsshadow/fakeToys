# 审批事件自动化 + 超时提醒：设计与最小切片评估（t954）

- 日期：2026-12-21
- 性质：设计 + 最小切片评估，**本轮零产品代码改动**（理由见 §5）
- 依据：`docs/work/cross/research/2026-12-18-oa4rust-online-benchmark.md:90`（候选 2）、`docs/work/oa4rust/audits/2026-12-20-004-approval-event-automation-recon.md`（t764 侦察）、`docs/work/oa4rust/notes/2026-12-20-106-approval-timeout-tick-partial.md`（t765/t769/t771/t774/t775）

## 1. 取证

### 1.1 工作流事件挂点（都在 `crates/processplatform_service_processing`）

| 事件 | handler | 位置 | 事务/边界 |
|---|---|---|---|
| task completed | `task_complete` | `src/lib.rs:4306` | 业务写完后 `tx.commit()` 在 `:4419`；提交后已在 `:4428-4439` 调 `run_timeout_tick`（触发 B 的现成先例，失败只 `tracing::warn`） |
| task rejected | `task_reject` | `src/lib.rs:4448` | 提交后同样调 `run_timeout_tick`（`:4532-4537`） |
| task completed（信号） | `work_processing_signal` | `src/u2.rs:2639`，`UPDATE x_task SET task_status='completed'` 在 `:2665-2666` | 已有「投影幂等」注释（`:2661-2662`）与 `pp_c_taskcompleted` 补写 |
| task claimed | `task_claim` | `src/lib.rs:4219` | — |
| task transferred | `task_transfer` | `src/lib.rs:4550` | — |
| work started / completed | `work_start` / `work_complete` | `src/lib.rs:4069` / `:4129` | — |
| work terminated / retracted | `work_v2_id_terminate` / `work_v2_id_retract` | `src/lib.rs:893` / `:947` | — |
| job deleted / work retracted（取消 task） | `job_delete` / `work_v3_retract_body` | `src/u2.rs:967`（`x_task` 置 cancelled 在 `:984`）/ `:2563`（`:2597`） | — |

结论：事件挂点密集且都在同一 crate；插入事件的理想位置是**业务事务内、状态更新之后**（见 §2.3）。

### 1.2 有没有事件总线 / outbox

| 检索 | 结果 |
|---|---|
| `outbox|Outbox`（`oa4rust/backend` 全量） | **0 命中** |
| `webhook|automation_rule|trigger_rule` | 仅 `approval_automation.rs`（`:6` 注释「不做外部 webhook」）与生成代码里 `automation_rules_list` 的路由/测试名 |
| `pg_notify|LISTEN|NOTIFY`（crates） | **0 命中** |
| migrations 里的 event/outbox 表 | 只有 `x_cal_event` / `cal_event` 日历表，**无事件表** |

⇒ 没有事件总线或 outbox。现有唯一「事件机制」是 `approval_automation.rs` 的静态规则表 + `TimerRegistry` 定时器。

### 1.3 t765 系列提醒实现（参照）

- 纯函数：`plan_timeout_reminders(now, sla, tasks)`（边界 `now <= deadline` 不提醒、幂等键含 deadline）、`plan_timeout_tick`（先跳过无负责人任务）、`run_timeout_tick(client, now, sla)`。
- 投递：`deliver_in_app_messages`，`INSERT INTO x_message_instant (...) ON CONFLICT (id) DO NOTHING`（SQL 在 `approval_automation.rs:254-256`，`:256` 就是 `ON CONFLICT (id) DO NOTHING`）。表定义 `migrations/032_create_assemble_control_tables.sql:1993`。
- 调度接线：`TimerRegistry` 在 `src/lib.rs:4767`（`pub mod timer`），ticker 默认 30s（`TIMER_TICK_SECONDS`）`start_background_with_interval` 在 `:4826`，`run_timeout_tick` 调用在 `:4848`；SLA 用 `APPROVAL_TIMEOUT_SLA_SECONDS`（默认 24h，仍是产品口径占位）。
- 多实例认领先例：`TimerRegistry::tick` 用 DB 条件更新原子认领（`fired_at IS NULL AND cancelled_at IS NULL`，见 `:4862-4865` 文档与实现）——outbox worker 应沿用同型认领。
- 测试：`t771_timeout_tick_is_idempotent`（`#[ignore]`，带库）、`t775_ticker_triggers_timeout_tick`（带库，ticker 接线可证伪）、规划层 4 条时钟/幂等测试；t774 做过精确 DB 注入反证（删 `:256` 的 `ON CONFLICT` → 主键冲突红）。管理出口 `automation_rules_list` / `automation_enabled_set`（`is_admin`），路由 `src/routes.rs:11,64`。

## 2. 设计

### 2.1 规则模型

```
AutomationRule {
  id: String,                  // 稳定 id，进入幂等键
  event_type: EventType,       // task.completed | task.rejected | task.cancelled | task.created | task.timeout
  condition: Option<Condition>, // 结构化（字段等值/集合），不引入 DSL 字符串
  action: Action,              // Webhook { url, secret_ref } | InAppMessage { target, title, body } | Reminder { sla, repeat }
  enabled: bool,
  created_by, created_at, updated_at, deleted_at
}
```

事件载荷（payload）固定为：

```
{ event_id, event_type, task_id, work_id, activity_id, process_id, person,
  from_status, to_status, occurred_at }
```

条件只在入队时对 payload 求值（等值/`IN`/存在性），因此重放同一条事件永远得到同一判定，不依赖投递时的库状态。

### 2.2 存储：新表，不复用配置

| 表 | 用途 |
|---|---|
| `x_automation_rule` | 规则：`id PK, event_type, condition jsonb NULL, action_kind, action jsonb, enabled bool, created_by, create_time, update_time, deleted_at`；部分索引 `(event_type) WHERE enabled AND deleted_at IS NULL` |
| `x_automation_outbox` | 事务性 outbox：`id BIGSERIAL PK, idempotency_key TEXT NOT NULL UNIQUE, rule_id, event_type, payload jsonb, status TEXT CHECK (pending|delivering|delivered|dead), attempts int, next_attempt_at timestamptz, last_error text, locked_at timestamptz, create_time, delivered_at`；索引 `(status, next_attempt_at)` |
| `x_automation_delivery` | 投递审计：`outbox_id, attempt_no, http_status, error, duration_ms, create_time`（重试历史，不覆盖） |

不复用配置的理由：规则需要逐行 enable/归属/审计，outbox 需要 `UNIQUE` 幂等键与状态机；塞进一个配置 blob 会同时丢掉这两点。仓库现有 `secret_config`（`migrations/007_secret_config.sql`）是**程序初始化用的单行 AES-256-GCM 密文**，不是通用密钥库；最小切片里 webhook 签名密钥用部署环境变量（如 `AUTOMATION_WEBHOOK_SECRET`），每规则独立密钥留到后续。

### 2.3 执行：事务内入队 + 异步 worker

1. **入队**：在 §1.1 的 handler 业务事务内、状态更新之后执行 `INSERT INTO x_automation_outbox (...) VALUES (...) ON CONFLICT (idempotency_key) DO NOTHING`。业务回滚 → 事件一起回滚；业务提交 → 事件与状态原子一致。**不在请求路径里发 HTTP**。
2. **worker**：`processplatform_service_processing` 里新增一个 tokio 循环（与 `TimerRegistry` 同模式，5s 间隔），认领：

```sql
UPDATE x_automation_outbox SET status='delivering', attempts=attempts+1, locked_at=now()
WHERE id IN (
  SELECT id FROM x_automation_outbox
  WHERE status='pending' AND next_attempt_at <= now()
  ORDER BY id FOR UPDATE SKIP LOCKED LIMIT 20
) RETURNING *;
```

3. **投递**：webhook `POST`，超时 5s，`HMAC-SHA256(body)` 放 `X-Automation-Signature`，`X-Automation-Event-Id` = 幂等键；2xx 视为成功。站内信/提醒动作复用 `deliver_in_app_messages`（`ON CONFLICT` 天然幂等）。
4. **重试**：指数退避 1m/5m/30m/2h/12h（最多 5 次）→ `dead` + 管理端可见；`next_attempt_at` 持久化，进程重启不丢。
5. **崩溃恢复**：`delivering` 且 `locked_at < now() - 5min` 的租约过期行重置为 `pending`。

同步执行的方案被否：webhook 会把外部延迟/故障耦合进审批请求；站内信虽可同步，但统一走 outbox 只有一条路径。

### 2.4 幂等

- 入队键沿用现有 `automation_key` 口径：`automation:<rule_id>:<event_type>:<task_id>`（`approval_automation.rs` 已有同型键，不含时间戳），由 `UNIQUE(idempotency_key)` 兜底；同一业务事件被重复提交/重放只会有一行。
- 投递是 **at-least-once**：HTTP 语义下无法端到端 exactly-once。因此对外暴露 `X-Automation-Event-Id` 供接收方去重，并在文档里写明「恰好一次入队 + 至少一次投递 + 接收方按键去重」。
- 多 worker：`SKIP LOCKED` + 状态 CAS；与 `TimerRegistry::tick` 的原子认领同思路。

### 2.5 权限与审计

- 规则 CRUD：仅 admin（`shared::middleware::is_admin`，与现有 `automation_rules_list`/`automation_enabled_set` 一致）。
- URL 校验（SSRF）：只允许 `https`；拒绝 userinfo、非 80/443 之外的端口可配；解析后拒绝 loopback/私网/link-local/云元数据地址（`169.254.169.254`）；不跟随重定向或重定向后重新校验；请求体上限。
- 密钥：只写不读，列表接口返回掩码/引用名，永不回显明文。
- 审计：规则变更（who/before/after）+ `x_automation_delivery` 逐次投递记录；outbox 本身即事件审计。

## 3. 与既有约定对齐

| 约定 | 做法 |
|---|---|
| 迁移编号 | 下一个是 **125**（当前最大 `124_drop_redundant_prefix_indexes.sql`），成对 `125_...sql` + `125_..._rollback.sql`，`CREATE TABLE IF NOT EXISTS`，风格仿 121-124 |
| DTO | Rust 结构体 + serde；按本仓契约测试范式（同 cms 的 `dto/contract.rs` / `totaled_list_row`）：键集合、字面 JSON 形状、字段类型 |
| OpenAPI / 生成代码 | 新管理路由注册在 `src/routes.rs`；本仓有四份快照（openapi/artifacts/gentests/migorder）需重新生成。现成的 `automation_rules_list` 就是全链路样板：路由 `routes.rs:64`、生成测试 `tests_generated.rs:13`、parity `crates/parity/src/generated_tests.rs:56268`、MCP 工具 `crates/mcp_server/src/generated_routes.rs:24417` |
| 错误映射 | 统一 `AppError`（`BadRequest`/`Forbidden`/`NotFound`/`Internal`，`internal_with_source` 带 `file:line`）；webhook 投递错误**不得**冒泡到工作流 handler，只记日志（与 `:4428-4439` 的 `warn` 同口径） |

## 4. 最小切片建议

**一条规则类型**：`task.completed → webhook POST`，端到端：

1. 迁移 125：`x_automation_rule` + `x_automation_outbox`（+ rollback）。
2. 规则 CRUD（admin）：list/create/update/delete，含 URL 校验与密钥掩码。
3. 入队：`task_complete` 事务内、状态更新后插 outbox（`ON CONFLICT DO NOTHING`）。
4. worker：认领 → POST → 退避重试 → dead。
5. 测试：DTO 契约；服务测试「完成一次任务 → outbox 一行；重复提交仍一行」；worker「两个并发认领只取到一行」；退避纯函数表驱动；SSRF 校验单测。注入反证：去掉入队 → 服务测试红；去掉 `UNIQUE` → 重复入队测试红。

**工作量：M（约 2-3 人日）**：迁移 0.5、CRUD+校验 0.5、入队 0.5、worker 1、测试 1。

**风险**：
1. SSRF / 密钥外泄是最高风险（规则可由 admin 配置任意 URL），必须带 §2.5 的校验；现有模块明确「不做外部 webhook」正是出于此。
2. 多实例重复投递：由 `SKIP LOCKED` + 幂等键兜住，但仍可能一次事件多次 HTTP（at-least-once），须在对外契约里写明。
3. 产品口径未定：哪些事件、重试上限、SLA；先用 env 常量占位（同 `APPROVAL_TIMEOUT_SLA_SECONDS`）。
4. 生成代码快照会带来一次大 diff（parity/mcp/openapi），审查成本高。
5. 事件在事务内入队意味着 outbox 写失败会让整个审批动作失败——这是刻意的（事件与状态强一致），但要在 handler 里把 outbox 错误映射为可诊断的 `AppError`。

## 5. 原型代码：本轮零改动

- 「outbox 幂等键唯一约束」的契约在现有代码里**已经是最小原型**：`automation:<rule>:<event>:<task_id>` 键 + `x_message_instant` 主键 + `ON CONFLICT DO NOTHING`，并且 t771 带库测试证明「同键重放只落一行」，t774 的注入反证证明「去掉 `ON CONFLICT` 立刻红」（主键冲突原文也记录在 t765 note）。webhook outbox 只是把同一个模式换到新表，约束语义没有新东西需要原型。
- 若要写新的原型，最便宜的是「迁移 125 + `#[ignore]` 带库测试（同键插两次，第二次 0 行）」，但本会话没有可用 PG，写了也无法执行验证；按「没有证据就不写不可验证的代码」的口径，本轮不写。

## 6. 门禁

| 命令 | 退出码 |
|---|---|
| `node scripts/check-docs-integrity.mjs` | 0 |

本轮无代码改动，crate 级 fmt/check/test 不适用。
