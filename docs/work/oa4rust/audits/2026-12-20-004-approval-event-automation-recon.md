# 审批事件自动化 + 超时提醒：最小切片设计侦察（t764）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 性质：只读设计侦察，**零代码改动**。

## 1. 取证

### 1.1 「没有事件/自动化机制」这一前提已经不稳

全仓 grep（t388 那一轮，`webhook|automation_rule|trigger_rule|event_rule`，排除生成代码）当时是 **0 命中**。但本会话之后已经落了两个真实切片：

| 模块 | 已有能力 |
|---|---|
| `oa4rust/backend/crates/processplatform_service_processing/src/approval_automation.rs` | 静态规则表 `AUTOMATION_RULES`（`task_completed → 站内信`）、幂等键 `automation:<rule>:<event>:<task_id>` + 确定性 message id、投递 `INSERT INTO x_message_instant ... ON CONFLICT (id) DO NOTHING`、admin 出口（`is_admin`）、目标越界/越权拒绝 |
| `oa4rust/backend/crates/processplatform_assemble_surface/src/approval_sla.rs` | 可注入时钟的 `approval_overdue(now, sla, tasks)`（恰好到点不算）、幂等键 `approval-overdue:<task_id>:<deadline>`、admin 只读出口 `GET .../approval/overdue/list` |

⇒ 最小切片所需的三块基础设施（规则表、恰好一次、可注入时钟）**已经存在**；缺的是**调度**与**把超时提醒接到动作**。

### 1.2 可复用设施

| 关注点 | 现状 | 位置 |
|---|---|---|
| 审批状态变更点 | `task_complete` / `task_reject` / `work_v2_id_retract` / `work_v2_id_terminate` 等 service 层 handler；完成 hub 也写 `x_task`/`pp_c_taskcompleted` | `crates/processplatform_service_processing/src/lib.rs`（`work_v2_id_terminate:881`、`work_v2_id_retract:925`、`task_id_urge:1478`；`task_completed` 投影 hub 在 `:526` 附近） |
| 通知 / 站内信 | 站内信表 `x_message_instant(id PK, body, type, person, title, consumed, create_time)`；实时通道是 `realtime` 的 WebSocket | `crates/message_assemble_communicate/src/lib.rs`（INSERT 示例 `:2902`）；`crates/realtime/src/lib.rs`（`ws_route:562`） |
| 定时任务 / 调度 | `TimerRegistry`（内存注册 + `x_timer_job` 恢复 + ticker），在 `routes.rs` 启动时 restore 后启动 | `crates/processplatform_service_processing/src/timer.rs`；`src/routes.rs:15`、`:20-31` |

## 2. 最小切片设计（可独立落地）

**触发 → 动作 → 幂等 → 测试时钟**，四个要素都落在已有结构上：

```
触发 A（超时）：TimerRegistry 的 ticker 每分钟跑一次
  → 读 x_task 待办（deleted_at IS NULL AND task_status IN ('active','pending','processing')）
  → approval_overdue(now, sla, tasks)                  // approval_sla.rs，纯函数、now 由 ticker 注入
触发 B（完成）：task_complete / task_reject 成功后调 plan_actions(event, AUTOMATION_RULES)
                                                     // approval_automation.rs
动作：deliver_in_app_messages(client, &actions)       // x_message_instant + ON CONFLICT DO NOTHING
幂等：message id = auto-<key>，key 含 task_id + deadline（超时）或 task_id + event（完成）
     ⇒ 多 worker / 重放都只会落一行（DB 唯一键保证）
测试：假时钟（now 参数）三态断言 + 同一次 tick 跑两遍只产生一条消息
```

**代码落点（建议，未实施）**
- `approval_automation.rs`：新增 `pub async fn run_timeout_tick(client, now, sla, tasks) -> Result<usize, AppError>`（内部复用 `plan_timeout_reminders` 与 `deliver_in_app_messages`）。
- `timer.rs`：ticker 内每 N 分钟调用一次 `run_timeout_tick`（时钟从这里注入，其余逻辑保持纯函数）。
- 无需新表、无需迁移：幂等由 `x_message_instant.id` 主键承担。

**测试策略**
1. 边界：`now == deadline` 不提醒、`deadline+1s` 提醒一次、再推进 1 小时不重复（已有 `approval_timeout_clock_boundaries` 同型）。
2. 重放：同一 tick 连跑两次，`x_message_instant` 只新增 1 行（`ON CONFLICT` 返回 0）。
3. 注入反证：把 `now <= deadline` 改成 `<` → 恰好到点用例红；把 ON CONFLICT 去掉 → 重放用例红。

## 3. 明确不做

| 不做 | 理由 |
|---|---|
| 自定义规则 DSL / 条件表达式 | 需要一个解析器 + 沙箱 + 版本化规则，工作量 L；当前静态表已能验证价值 |
| 外部 webhook 签名 / 投递重试 | 引入 SSRF、密钥管理、重放攻击面；站内信已足够闭环 |
| UI 规则编辑器 | 依赖上面两项；没有规则 DSL 之前没有可编辑的东西 |
| 多级升级链（escalation） | 需要产品口径（几小时升级给谁） |

## 4. 工作量与风险

- **工作量：S–M**（基础设施已在：规则表/幂等/时钟/站内信表/调度器）。主体是 `run_timeout_tick` + ticker 接线 + 带库测试。
- **风险**
  1. 调度器多实例：`TimerRegistry` 是进程内内存注册，多 worker 会各自 tick；幂等键（DB 主键）能兜住重复投递，但会有多余的 SELECT/INSERT 尝试 —— 可接受，若要更严可在 tick 起点加 `pg_try_advisory_lock`。
  2. SLA 值与提醒频率是产品口径（当前 24h 是占位常量）。
  3. `x_message_instant` 的消费端（未读数、WebSocket 推送）是否会自动反映新消息，需在实现时核对。
