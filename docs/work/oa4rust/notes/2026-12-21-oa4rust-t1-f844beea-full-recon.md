# t1 — oa4rust 全面盘点（页面/按钮/交互/接口/数据/权限）

日期：2026-12-21　执行：oa4rust-dev　状态：完成

## 去重与范围

- 先读近期 docs/work/oa4rust/notes（t981/t983/t984/t986/t1000/t1028/t1030/t1035 等）与 git log -20。
- 已收口、本轮不重复：
  - 测试行为化线（#48–#62，t689/t792/t1028 等）：属测试断言改造，非产品业务缺口，且他人正在按 #62 向下推进。
  - DTO 收敛线（2026-12-16-002）：已关闭。
  - 后端缺陷审计 R3（t367/t379）：0 条高置信后端缺陷；R3-1 PATCH 无路由不可利用；worktime_minutesofworkday 为死端点、serialnumber_generate 为只读查询，均已划掉。
  - 前后端契约审计（t373）：242 前端调用为 0 引用死包装、47 方法错配全在死包装上；核心链（登录/组织/表单）无缺口。
- 全仓生产代码（desktop/mobile/backend，排除测试）grep `开发中|敬请期待|未实现|TODO|mock 数据|写死` 无真实 stub；"占位" 命中全是合法空值展示（—）与测试断言。
- mobile 17 页全部经 `@/services` 接真实后端（calendar/collect/contacts/doc/index/login/message/mine/recycle/search/team 等均非假页）。
- 桌面 `/admin/automation-rules` 已在 main.ts:228-232 注册，且在 pcPrimaryNav.ts:51、:107 有导航入口 → 用户可达，非隐藏页。

## 问题清单（按 用户价值×确定性×可验证性 排序）

### 【P1·已确认·本轮可闭环】自动化规则管理「列表」请求路径错：单数 /automation/rule，后端只注册复数 /automation/rules

- **现象**：管理员打开「系统管理 → 自动化规则」页，列表加载必然失败（GET 打到只接受 POST 的路径 → 405/错误信封），页面停在错误态；新建/编辑/删除成功后都会重新 load()，因此整页 CRUD 管理界面不可用。用户看不到任何规则，也无法通过界面维护审批后自动动作。
- **证据**：
  - `oa4rust/frontend/packages/apis/src/domainFacades.ts:120` → `api.get('/processplatform/service/processing/automation/rule', { params })`（单数）
  - `oa4rust/backend/crates/processplatform_service_processing/src/routes.rs:67` → `.route("/processplatform/service/processing/automation/rules", get(automation_rules_list))`（复数）
  - 权威路由-方法清单元 `oa4rust/tests/contracts/backend-route-methods.fixture.ts:2457-2459`：`/automation/rule`: ['POST']；`/automation/rules`: ['GET']；`/automation/rule/{}`: ['DELETE','PUT']。即单数路径绝无 GET。
  - 同门面其余三个方法正确：create POST 单数（:129）、update PUT 单数+id（:133）、delete DELETE 单数+id（:140），与 routes.rs:64/:66-68 一致 → 仅 list 一处错。
  - 后端四个 handler 均正确做了 `shared::middleware::is_admin` 门禁（approval_automation.rs:283/341/430/461/489），权限侧无缺口。
  - 现有测试 `oa4rust/frontend/packages/apis/src/domainFacades.automation.test.ts:71,90,98` 用同一个 `BASE = '.../automation/rule'` 断言 list 也是单数 → 测试把错误路径固化了，所以此前一路绿灯。这是漏检根因。
- **复现路径**：admin 登录桌面端 → 系统管理 → 自动化规则 → 观察列表区显示加载错误（AsyncState error），规则表不出现；点「刷新」仍失败。
- **影响面**：功能完整性（整页不可用）／业务正确性（管理员无法配置审批完成后的 webhook/站内消息自动动作）／体验（错误态无自解释）。
- **拟验证方式**：RED→GREEN。先把 `domainFacades.automation.test.ts` 的 list 断言改为复数 `.../automation/rules`（保留 create/update/delete 的单数 BASE），运行该测试确认变红；再将 `domainFacades.ts:120` 改为复数，确认转绿；补一条「list 路径必须等于后端 fixture 中 GET 注册的路径」的跨层契约断言；跑受影响前端包测试与 TS 类型检查。后端无需改动。
- **本轮可闭环**：是。两处前端文件、最小外科改动、无需后端/迁移、可 RED→GREEN 完整验证。

### 【P2·已确认·价值中·本轮可闭环但需产品确认设计意图】进程内总开关只有展示、无操作入口

- **现象**：AutomationRulesView.vue:14 只显示「进程内总开关：已启用/已停用」，无任何开关按钮；后端 `POST /automation/enabled`（automation_enabled_set，routes.rs:63，admin 门禁 approval_automation.rs:341）在前端 0 引用（grep automation/enabled 仅命中测试与本视图展示）。
- **证据**：`oa4rust/frontend/apps/desktop/src/views/AutomationRulesView.vue:14,116,131`；`oa4rust/backend/crates/processplatform_service_processing/src/routes.rs:63`；`oa4rust/tests/contracts/backend-route-methods.fixture.ts:2456`。
- **影响面**：功能完整性（后端已有的能力用户够不着）。
- **拟验证方式**：若确认开关应暴露，补前端按钮+门面方法+定向测试；但后端注释称「进程内总开关」，重启即复位，暴露后需向管理员解释非持久化，否则可能误导。
- **本轮可闭环**：待产品确认；不作为 oa-impl-a 首选。
- **t4 补充取证（oa4rust-dev，2026-12-21）**：该开关实际是**惯性/展示位**，暴露按钮会变成假交互，不能作为最小外科修复闭环：
  - `approval_automation.rs:326` 注释原文「进程内热开关保留（worker 不读它，仅管理面展示）」；
  - 全仓 `git grep automation_enabled` 显示 `automation_enabled()` 只在 list handler (:327) 被读；setter 只在 POST /automation/enabled handler (:348) 被调用；
  - 投递链 `automation_outbox.rs:453-465 match_rules_for_event` 的 SQL 是 `WHERE enabled = true AND event_type = $1`（只看每条规则自己的 DB enabled 列，不看进程内总开关），`enqueue_matching_rules` (:485-503) 也不读总开关；
  - 设计取舍在 `2026-12-21-t986-automation-rule-list-db.md:28` 已写明「worker 不读开关…保留仅管理面用，删它需要同步改 routes/tests_generated」。
  - 结论：在 worker 真正把总开关纳入门控之前，前端加开关按钮只会改一个不影响自动化的展示值，违反「不虚构业务规则、不用假交互掩盖」的红线。需产品先决定：总开关是否应成为全局 kill switch（若能，后端接线+带库测试+前端按钮一起做，非本轮最小改动）；否则应移除/明确标注该展示位。此条 t4 不实施。

### 【P3·已确认·价值中低·本轮不闭环】自动化 outbox 无管理界面

- **现象**：后端有 `automation_outbox.rs` 工作器与重试/退避（t974/t978/t1029/t1033 已实现），但前端全仓 grep `outbox` 0 命中 → 管理员无法查看失败投递、手动重试或审计。
- **影响面**：可运维性/稳定性（失败动作无人感知）。
- **拟验证方式**：需要先定 UI 与接口契约（列表/重试端点），超出本轮最小修复范围。
- **本轮可闭环**：否（需设计新接口+页面，建议 oa-impl-b 或后续立项）。
- **t4 补充取证（oa4rust-dev，2026-12-21）**：`t981` note 曾计划 `GET /automation/outbox/list`（status 过滤 + payload.url 脱敏），但该单**零代码改动**，note 明确「本轮上下文不够完成 5 个路由」。截至 t4，后端仍无 outbox 列表/重试路由（`git grep automation_outbox` 只命中 worker 与入队函数，无 handler/路由）。前端全仓 0 命中 outbox。要做需同时设计：后端只读列表（分页/status 过滤/URL 脱敏）+ 可选手动重试端点 + 前端管理页 + 导航入口 + 带库测试 + 生成物重跑，超出「最小外科修复」范围。t4 不实施。

### 【P4·低·已核验非缺陷】已排除项（避免下游重复立项）

- R3-1：PATCH 不在 requires_admin 清单，但全仓 0 个 PATCH 路由，不可利用。
- worktime_minutesofworkday（固定 420）：前端 0 引用的死端点；serialnumber_generate：只读查询非缺陷。
- 47 处方法错配 / 242 处前端独占调用：全在 `@dead` 死包装上（packages/apis/src/index.ts:9 标注），无真实用户链路。
- 时间单位「混用」4 项（t1035）：按外部契约均正确，0 改动。

## oa-impl-a 输入（最高价值可闭环项）

**选定：P1 — 自动化规则列表 GET 路径单数/复数错配。**

建议实施步骤（供 oa-impl-a 直接执行）：
1. 修改 `oa4rust/frontend/packages/apis/src/domainFacades.ts:120`：GET 路径 `/processplatform/service/processing/automation/rule` → `/processplatform/service/processing/automation/rules`（仅 list；其余三方法不动）。
2. 修改 `oa4rust/frontend/packages/apis/src/domainFacades.automation.test.ts:71`：拆出 `LIST_BASE = BASE + 's'`；把 :90、:98 两处 list 断言的 path 改为 `LIST_BASE`，:124 错误透传用 list 亦可随之指向 LIST_BASE。先跑一次确认 RED（断言复数、实现单数 → 失败）。
3. 实现改完再跑一次确认 GREEN；追加一条契约断言：list 的 GET 路径必须出现在 `oa4rust/tests/contracts/backend-route-methods.fixture.ts` 中且方法集包含 GET（防止再次与后端路由漂移）。
4. 跑 `oa4rust/frontend` 相关包测试与 `vue-tsc` / `tsc --noEmit` 类型检查（按仓库现有脚本），记录命令与结果。
5. 提交仅含上述两个前端文件的独立 commit，信息带 t1/t2 任务号；不碰后端、不碰 laiyipao/augmentor、不写凭据。

## t4（oa-impl-b）结论：清单内无「可安全闭环」的下一项

- P1 已由 t2 修复并经 t3 独立验证 PASS。
- P2 经 t4 取证：暴露总开关按钮会变成假交互（worker 不读开关，见上方补充），需产品先决定是否把总开关接为全局 kill switch；非最小改动，t4 不实施。
- P3 需设计新接口+页面（后端 outbox 列表/重试路由尚不存在 + 前端管理页），超出最小修复范围，t4 不实施。
- P4 均已核验非缺陷，无需改动。
- t4 实际交付：按 captain 指示，将 t2 引入的 `domainFacades.ts` 与 `domainFacades.automation.test.ts` 注释中的 `routes.rs:62` 校正为 `routes.rs:67`（纯注释，无新测试）；并补本 note 的 P2/P3 取证与遗留风险。
- 待 captain 决策：P2 的产品语义（是否全局 kill switch）或 P3 是否立项为独立设计任务；在此之前本线无证据充分且可安全闭环的下一项。