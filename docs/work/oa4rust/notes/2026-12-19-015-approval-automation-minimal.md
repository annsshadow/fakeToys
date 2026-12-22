# 审批事件自动化最小后端切片（t388）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 范围：`oa4rust/backend/crates/processplatform_service_processing/src/`（唯一改动目录）+ 本 note。
- 不做外部 webhook（避 SSRF/凭据外泄），不发真实通知之外的东西。

## 1. 取证

| 问题 | 结论 | 证据 |
|---|---|---|
| 全仓是否已有事件自动化原语 | **零** | `grep -i webhook|automation_rule|trigger_rule|event_rule` on crates/**/*.rs（排除生成测试）→ 0 命中 |
| 站内信原语在哪 | `x_message_instant` 的 INSERT | `oa4rust/backend/crates/message_assemble_communicate/src/lib.rs:2902`（列 `id, body, type, person, title, consumed, create_time`） |
| 参考的 message_create/send | calendar 与 jpush | `crates/calendar_assemble_control/src/u2.rs:1109`、`crates/jpush_assemble_control/src/lib.rs:939` |
| 任务完成 hub | `task_completed` 的已办投影入口 | `crates/processplatform_service_processing/src/lib.rs:524-545` |
| 可注入时钟/幂等模式 | t383 `approval_sla.rs` | `crates/processplatform_assemble_surface/src/approval_sla.rs`（`now` 参数注入、`approval-overdue:<task_id>:<deadline>`） |
| admin 判据 | 本 crate 既有写法 | `lib.rs:443`、`:474`：`shared::middleware::is_admin(pool, &session.person_unique)` |

## 2. 实现（approval_automation.rs）

- **规则表**：`AUTOMATION_RULES` 静态配置（`task-completed-inapp`：`task_completed` → 站内信）。
  选型理由：本任务 In scope 只有本 crate 的 `src/`，没有 migrations，所以不建库表；要持久化规则时另开迁移任务。
- **恰好一次**：幂等键 `automation:<rule_id>:<event_type>:<task_id>`（不含时间戳，重放时间不同也一样），
  站内信 id 由键确定性派生（`auto-<key>`，不用随机 UUID），投递用
  `INSERT INTO x_message_instant ... ON CONFLICT (id) DO NOTHING` 并返回真正新插入的条数。
- **可注入时钟**：`plan_timeout_reminders(now, sla, tasks)` 只接受 `now` 参数，内部不取时钟。
  边界显式钉死：`now <= deadline` 不提醒（**恰好到点不算超时**）；同一任务同一 SLA 窗口只提醒一次
  （键 = `approval-timeout:<task_id>:<deadline 秒>`），时钟推进 1 小时或 25 小时都不重复，重新指派（arrived_at 变）才换新键。
- **管理出口**：`GET /processplatform/service/processing/automation/rules`（规则 + 开关状态）、
  `POST .../automation/enabled`（进程内开关）。两者都要求会话 + `is_admin`，非匿名。
- **越界/越权拒绝**：`validate_target` 拒绝空、非法字符、通配（`*`/`all`/`everyone`）与
  `role:`/`system:`/`admin:` 前缀，返回 `AutomationError` 的明确变体。本 crate 没有审计设施，
  按任务允许的兜底**返回明确错误**，不静默成功。

## 3. RED → GREEN（三条，均为真实注入后还原）

| 注入 | 结果 |
|---|---|
| 「每条事件触发两次」（`plan_actions` 末尾把首条动作再 push 一次） | exit 101：`assertion left == right failed  left: 2`（重放/单次投递用例红）；还原后 `test result: ok. 1 passed` |
| 「恰好到点算超时」（`now <= deadline` 改成 `now < deadline`） | exit 101：`test result: FAILED. 0 passed; 1 failed`（时钟边界用例红）；还原后 `1 passed` |
| 「去掉特权目标拒绝」（`if matches!(...)` 前加 `false &&`） | exit 101（越权拒绝用例红）；还原后 `1 passed` |

注：第三条第一次注入时测试仍是绿的（`role:admin` 等先被字符集判据拦下）；给测试补了
「`all`/`everyone` 必须报 `PrivilegedTarget`（而不是被字符集顺手拒绝）」的断言后才可证伪。

## 4. 验证退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `cargo +1.100.1 test -p processplatform_service_processing --lib automation_` | 0 | 4 passed |
| `cargo +1.100.1 check -p processplatform_service_processing --all-targets` | 0 | Finished |
| `cargo +1.100.1 fmt --check` | 0 | 无 Diff |
| 全量 `cargo test -p processplatform_service_processing --lib`（带真实 PostgreSQL） | 0 | 269 passed / 0 failed / 20 ignored。无库时那 9 条带库用例会 `ConnectionRefused`；起一次性 PG（全量迁移）后全绿 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 5. 生成物影响（如实记录，未越界修）

新路由会让 `crates/openapi/src/lib.rs`、`crates/mcp_server/src/generated_routes.rs`、
`crates/parity/src/generated_tests.rs`、`crates/processplatform_service_processing/src/tests_generated.rs`
漂移；这些文件不在本任务 In scope，需 captain 侧统一跑生成器。字段清单默认只扫 surface crate，未受影响。

## 6. 未做与理由

- 外部 webhook：任务明确不做。
- 规则持久化 / 多规则引擎 / 按应用覆写：需要迁移与产品口径，非本切片。
- 真实通知触达（WebSocket / 消费端）：本切片只规划动作并落站内信表；发送链路另立。
- 开关持久化：进程内 `AtomicBool`，重启回默认开（已注明）。
