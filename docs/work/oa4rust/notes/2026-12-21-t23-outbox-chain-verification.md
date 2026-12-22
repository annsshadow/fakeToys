# outbox 投递链前置缺口独立核验（t23）

> 只读核验，未改任何源码。基线 HEAD af64d687（与 t19 的 734a9ae 不同，结论在新 HEAD 复核）；`oa4rust/backend/crates/processplatform_service_processing` 与 `oa4rust/backend/migrations` 在工作树中干净。
> 方法：全仓 `git grep`（含 docs/deploy/frontend/mobile/scripts，不只看 backend），逐条找正例与反例；对 `docs/` 只作旁证，不当作实现证据。

## 1. 逐条判定

| # | t19 声称 | 判定 | 证据（文件:行号） | 反例搜索（是否另有路径） |
|---|---|---|---|---|
| 1 | worker 无生产启动点 | **确认缺口** | `run_outbox_once` 定义 `automation_outbox.rs:152`；调用者只有同文件测试 `:361/:379/:397/:413` 与 `tests_generated.rs:4581` 的 SKIPPED 注释。`TimerRegistry::start_background_with_interval`（`lib.rs:4847-4881`）只跑 timer tick + 超时提醒；`maintenance::start_background`（`maintenance.rs:27`，调用点 `routes.rs:45`）只跑 `run_log_long_detained`（:40）与 `run_touch_delay`（:52）。 | 已查：全仓无其它 `run_outbox_once` 调用；`start_background` 调用点仅 `routes.rs:39/45` 与测试；worker 内无 `cfg(feature)`；无 `AUTOMATION_*` 环境变量；`oa4rust/deploy` 无 outbox 命中；后端只有一个二进制（`src/main.rs`），无独立 worker/bin；无 cron/pg_cron 作业。**未找到反例。** |
| 2 | 生产 OutboxSender 未实现 | **确认缺口** | trait `automation_outbox.rs:30`；注释 `:9`、`:29` 明说生产实现 TODO。全仓 `impl OutboxSender` 只有测试里的 `FakeSender`（`:235`）与 `HangSender`（`:301`）。该 crate 的 `Cargo.toml` 无 reqwest 依赖。 | 已查：无其它 crate 提供 sender；无 webhook 发送模块（backend 内 `webhook` 只出现在规则校验与注释）。**未找到反例。** |
| 3 | 入队 payload 无 url（worker 只认 payload.url） | **确认缺口（且是投递链核心断点）** | 入队点 `lib.rs:4434`：`json!({ task_id, work })`；`match_rules_for_event` 只 `SELECT id, event_type`（`automation_outbox.rs:460`）；`outbox_target` 只读 `payload.url`（`:49-51`）；`run_outbox_once` 缺 url 直接按失败处理（`:160-171`）。唯一生产 INSERT 在 `approval_automation.rs:1142`，payload 原样写入。 | 测试里 `automation_outbox.rs:257` 手工 seed 了 `{"url":"/hooks/x",...}`，证明「有 url 时 worker 能投递」；但生产路径没有任何地方写入 url。message 动作也没有落库通道（worker 不引用 `action_type/action_config`；`x_message_instant` 只用于超时提醒 `approval_automation.rs:243-269`）。**反例仅限测试。** |
| 4 | 表无 last_error | **确认缺口** | 迁移 `125_automation_outbox.sql:5-25` 无该列；全 crate + migrations `last_error` 0 命中。`settle_outbox_delivery`（`automation_outbox.rs:91-136`）失败时只改 status/attempts/next_attempt_at。 | 只在设计文档 `2026-12-21-t954-approval-automation-design.md:72` 提出过，未实现。**未找到反例。** |
| 5 | 无保留期清理 | **确认缺口** | 全仓 `DELETE FROM x_automation_outbox` 6 处全部在 `#[cfg(test)]` 测试模块（`approval_automation.rs:1166/1220`；`automation_outbox.rs:250/292/520/598`）。维护循环只有两条能力（`maintenance.rs:40/52`）。worker 无删除/归档逻辑。 | 迁移 rollback 的 `DROP TABLE` 是回滚不是保留期；无 cron/pg_cron；无 RETENTION 配置。**未找到反例。** |

## 2. 生产是否真的完全无法投递

**是（在仓库与部署脚本范围内）：确认缺口。** 生产二进制里 `x_automation_outbox` 只有写入与表结构，没有任何调用 `run_outbox_once` 的代码，也没有 `OutboxSender` 的生产实现。

保留一句边界：如果仓库之外存在人工/外部运维进程直接跑 SQL 或调用这些库函数，仓库内没有文档、脚本或配置证据；本结论只对仓库可审计范围成立。

另一个容易混淆的点：worker **不是**「永远是 pending」。一旦（未来）接线，由于 payload 无 url，每条会在 5 次认领后进入 `failed` 死信（退避合计约 19 小时）；当前没有 worker，所以行永久停在 `pending`。

## 3. 影响面

| 影响 | 用户可见症状 | 严重度 |
|---|---|---|
| 自动化规则从不执行 | 管理员在「系统管理→自动化规则」建了 webhook/message 规则，审批完成后**什么也没发生**：webhook 不回调、站内信不出现 | high（功能整体无效） |
| 无失败反馈 | 没有错误提示、没有死信、没有通知；规则页显示正常，运维无从发现 | medium |
| outbox 只增不减 | 每次任务完成按匹配规则数写入 pending 行，永不清理；长期膨胀 | medium |
| 总开关误导 | `/automation/enabled` 只在规则页显示，worker 不读（`approval_automation.rs:49/53/327`），「已停用」也不影响入队（入队不检查开关） | low-medium |
| 规则删除留孤儿 | `rule_id` 无外键（迁移 125:7），删规则不删 outbox | low |
| 不受影响 | 审批完成本身（入队失败只 warning，业务照常 commit，`lib.rs:4438`）；超时提醒（独立路径，有 ticker）；规则 CRUD 页面 | — |

## 4. 结论

t19 的五条关键事实在 HEAD af64d687 上全部**确认成立**（0 误报、0 部分成立）。最关键的断点是第 3 条：即使补上 worker 与 sender，payload 无 url 仍会让所有投递失败，因此修复顺序应为 payload/动作通道 → sender → worker 启动，再做管理页。

