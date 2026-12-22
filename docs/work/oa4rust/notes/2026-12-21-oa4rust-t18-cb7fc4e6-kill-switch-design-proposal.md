# 自动化全局 kill switch 设计提案（t18，供产品决策）

- 日期：2026-12-21
- 状态：**提案，未实施**。队长/用户已批准真 kill switch，实现排期在 t21；本文件只回答「若要接成真正全局开关，需要哪些改动」，不替产品定语义。
- 背景：本轮 t18 已把桌面端「进程内总开关」假展示位移除（它既不响应操作、也不参与投递判断）。本提案给出把它恢复成**真全局开关**的完整工程清单。

## 1. 现状取证（为什么现在这个开关是假的）

| 事实 | 证据 |
|---|---|
| 开关是进程内 `AtomicBool`，不持久化，重启回默认开 | `backend/crates/processplatform_service_processing/src/approval_automation.rs:46-55` `static AUTOMATION_ENABLED: AtomicBool = AtomicBool::new(true)` |
| 唯一写入口是管理 set API（admin 鉴权） | `approval_automation.rs:335-352` `automation_enabled_set` → `set_automation_enabled(enabled)` |
| 唯一读取口是列表展示字段 | `approval_automation.rs:327` `("enabled", Value::Bool(automation_enabled()))` |
| **投递链完全不读该开关** | `backend/crates/processplatform_service_processing/src/automation_outbox.rs:453-480` `match_rules_for_event` SQL 仅 `WHERE enabled = true AND event_type = $1`（此 `enabled` 是规则表逐行列）；`automation_outbox.rs:485-503` `enqueue_matching_rules` 直接遍历匹配规则入队，全程无 `automation_enabled()` 调用 |
| 路由已注册 | `backend/crates/processplatform_service_processing/src/routes.rs:68` `POST /processplatform/service/processing/automation/enabled` → `automation_enabled_set` |
| 规则表已有持久化 enabled 列 | `backend/crates/.../migrations/126_automation_rule.sql`：`enabled BOOLEAN NOT NULL DEFAULT true` |
| 前端原展示位 | `frontend/apps/desktop/src/views/AutomationRulesView.vue`（t18 已移除 `masterEnabled` ref、列表 `enabled` 回显与 `.ar-master` 样式） |

结论：`AUTOMATION_ENABLED` 是「展示用影子开关」——关掉它，副作用只是列表里 `enabled:false`，审批完成仍照常投递自动化动作。用户若据此以为「已全局停用自动化」会被误导。

## 2. 语义必须先由产品拍板（工程不自定）

「真 kill switch」至少有两种语义，行为差异巨大，需产品明确选择其一：

| 方案 | 语义 | 影响 |
|---|---|---|
| A. 暂停投递（推荐先确认） | 开关关闭时，`match_rules_for_event`/`enqueue_matching_rules` 不再新入队；已入队 outbox 事件继续由 worker 投递排空 | 「新审批完成不再触发自动化」，但积压事件仍会发出；可预期、无数据丢失 |
| B. 暂停全部（含已入队） | 开关关闭时 worker 连 outbox 待投事件也跳过（或整体停 worker 消费） | 真正「一切自动化都停」，但需定义积压事件在恢复后是否补发、幂等键如何处理、是否产生重复 |

还需产品确认：① 关闭是「全局立即生效」还是「仅本进程」（多实例部署下进程内 AtomicBool 无法跨实例一致）；② 恢复后是否补发暂停期间的事件；③ 开关状态是否需审计（谁、何时、为何）。

## 3. 后端门控改造（两种语义的最小落点）

1. **持久化**：`AUTOMATION_ENABLED` 从进程内 `AtomicBool` 改为 DB 状态（建议单列配置表 `x_automation_setting(key, value, updated_at)`，key=`automation_global_enabled`），消除重启回默认开与多实例不一致。新增迁移脚本（沿用 126 之后的编号）。
2. **唯一门控入口**：把开关读取收敛到一个函数，例如 `global_automation_enabled(client) -> Result<bool>`；在 `enqueue_matching_rules`（`automation_outbox.rs:485`）入口处短路——关闭时直接返回 0 且**不调用** `match_rules_for_event`，避免「查了规则又不入队」的浪费与歧义。语义 B 还需在 worker 消费 outbox 的入口加同一门控。
3. **保留逐规则 enabled**：`match_rules_for_event` 的 `WHERE enabled = true` 不动——全局开关与逐规则开关是「与」关系，避免用全局开关覆盖规则级配置。
4. **set API**：`automation_enabled_set`（`approval_automation.rs:335`）改为写 DB 而非 `set_automation_enabled`，并保留 admin 鉴权（:341）；列表 `enabled` 字段（:327）改读 DB，使展示与投递读同一真值。
5. **审计**：新增开关变更审计行（actor=session.person_unique、动作、前后值、时间），或在现有审计设施里补一条；前端展示最近一次变更（可选）。

## 4. 测试（带库，RED→GREEN）

- 门控单测：开关关闭时 `enqueue_matching_rules` 返回 0 且 outbox 表无新增行（用 DB 测试夹具，参照 `automation_outbox.rs:505+` `rule_match_tests` 的 `DB_TEST_LOCK`/cleanup 模式）。
- 语义 A 回归：关闭前有已入队事件 → 关闭后 worker 仍能排空；语义 B 则断言不排空（按产品选定写断言）。
- 持久化：写 DB 后新开连接/模拟重启，`global_automation_enabled` 仍为关闭态（证明不再是进程内 AtomicBool）。
- 列表一致性：set 关闭后 `automation_rules_list`（:327）返回的 `enabled=false`，与投递门控读同一真值。
- 权限：非 admin 调 set API 仍 403（:341 鉴权不被改造破坏）。
- 反证：把门控短路注释掉 → 关闭态仍能入队，门控测试变红；还原后 SHA 一致。

## 5. 前端改动（t21 恢复并升级为真开关）

- 在 `AutomationRulesView.vue` 恢复一个**可操作的**全局开关控件（带 `data-testid`，如 `automation-global-toggle`），点击调用 `automationEnabledSet`（门面新增方法，走 `guardEnvelope`）。
- 开关状态从列表 API 的 `enabled` 字段读取（届时它是 DB 真值），不再有「影子展示」；失败不乐观更新、显示错误。
- 关闭态给明确文案：按产品语义写明「暂停新动作的投递，已入队事件仍会发出」（语义 A）或「暂停全部自动化」（语义 B）。
- 测试：点开关发出正确请求、状态随响应更新、失败回滚+报错、非 admin 不可操作。

## 6. 风险与开放问题

- **语义风险**（最高）：未定 A/B 前不要实现，否则可能把「暂停新投递」误做成「暂停全部」导致积压/重复投递，或反之给用户虚假安全感。
- **多实例**：进程内开关在负载均衡多副本下各副本状态独立，必须 DB 持久化才有「全局」意义。
- **迁移**：已有进程内开关使用者（若有）在升级后语义从「重启即恢复」变为「持久关闭」，需产品确认可接受。
- **幂等**：语义 B 的补发可能与 outbox 幂等键（`automation:<rule>:<event>:<task_id>`）交互产生「不补发」或「重复」两种结果，需明确。
- **OpenAPI/generated**：改 set API 响应或新增字段后需重生成 `crates/openapi/src/lib.rs`、`crates/mcp_server/src/generated_routes.rs`、`crates/parity/src/generated_tests.rs`（t986 已有先例）。

## 7. 建议下一步

产品先回答 §2 三个问题（语义 A/B、生效范围、审计），再按 §3→§4→§5 实施；工程不替产品拍板语义。
