# oa4rust 总体体验与数据闭环审计 + 优化升级路线（2026-12-27）

- 日期：2026-12-27
- 性质：只读审计 + 分阶段最小修复落地（16 个文件，另有本审计文档）
- 范围：`oa4rust/backend`、`oa4rust/frontend`、`oa4rust/mobile`、相关文档
- 口径：所有数字均为当前工作树实测；前端未运行 vitest/typecheck（`oa4rust/node_modules` 未安装），改动仅做静态核对；后端 `shared_db` 已跑 cargo 单测，见 §6。

## 0. 一句话结论

用户感受到的「缺、乱、对不上」不是零散 bug，而是五类系统性问题的叠加：

1. **信封/分页契约没有单一真源**：后端 `legacy_success` 把总数放顶层 `count`，前端每个视图各写一套回退链 → 漏读、错读、拿 `rows.length` 冒充总数；
2. **双视觉体系并存**：`@oa4rust/ui` 顶部仍导入旧 theme（dark/tokens/modern/ai-tokens/table/list/button），桌面又叠一层 `o2-design.css`，令牌互相依赖且数值冲突；
3. **页面能力不齐**：空壳卡片恒显示「—」、考勤页 63 处裸 `prompt()`、32 个视图只有 2 个用 `<DataTable>`、9 处裸 `<table>`；
4. **后端遗留面大**：628 处 `legacy_success`、773 处 `SKIPPED`、28 处 `NotImplemented`；3042 条 method+path 路由 vs 桌面实际使用的约 81 个门面方法；
5. **门禁与文档说真话能力不足**：`gen-api` 指向不存在的脚本、文档里的 crate/文件/页面数字漂移、约 130KB 生成式覆盖率测试不是行为验证。

## 1. 量化基线（2026-12-27 工作树实测）

| 指标 | 实测值 | 口径 |
|---|---|---|
| 后端 crate | 75 | `backend/crates/` 目录 75；`backend/Cargo.toml` `[workspace].members` 75 |
| 数据库迁移 | 247 个 `.sql` | `backend/migrations`（含回滚脚本） |
| 路由注册 | `.route(` 3246 处；静态解析 method+path 3042 条（GET 1653 / POST 995 / PUT 241 / DELETE 153） | `rg -o '\.route\(' backend/crates`；method+path 为既有静态解析口径 |
| `create_app()` 合并 | 65 处 `.merge()` | `backend/src/lib.rs` |
| 桌面视图 | 32 个顶层 `.vue` + 208 个 `.ts` = 240 文件 | `frontend/apps/desktop/src/views` |
| 移动端 | 16 个页面目录 / `pages.json` 17 条路由 / 底部 tabBar 5 项 | `mobile/src/pages`、`mobile/src/pages.json` |
| 前端 API 门面 | 约 337 个唯一 method+normpath；约 81 个出现在桌面 `.vue` | 既有审计口径（t373 及后续复核） |
| `legacy_success` | 628 处 | `rg -o legacy_success backend/crates --glob '*.rs'` |
| `SKIPPED` | 773 处 | 同上 |
| `NotImplemented` | 28 处 | 同上 |
| `<DataTable>` vs 裸 `<table>` | 2 处 vs 9 处 | 桌面 `views/*.vue` |
| 裸 `prompt(` | 63 处，全部在 `AttendanceApp.vue` | `rg -o 'prompt\(' ...` |
| 前后端对账（t373） | 前端 771 个 (method,path) vs 后端 3280 个；前端-only 242（全部死包装）；后端-only 2751；方法不一致 47 | `docs/work/oa4rust/audits/2026-12-19-002-frontend-backend-contract-audit.md` |

## 2. 用户感受 → 根因（按严重度）

### P0-1 「产出和消费对不上」：分页总数与响应信封没有单一契约

**证据**

- 后端 `ActionResult::legacy_success(data, count, size)` 把总数放信封**顶层** `count`（`backend/crates/shared_http/src/response.rs:209`；`success()` 默认 `count: Some(0)`）。待办 `processplatform_assemble_surface/src/task.rs:300-341`、已办 `taskcompleted.rs:329-356`、待阅 `read.rs:309-329` 均独立 `COUNT(*)` 后 `legacy_success(data, count, 0)`。
- 前端三视图原先把 `rawTotal` 写成 `response?.data?.count ?? response?.data?.total ?? response?.total`，**漏掉顶层 `response?.count`**；真机单信封 `{ data: [...], count: N }` 下永远取不到真实总数，退到 `rows.length` 冒充总数 → 分页总数恒为当前页行数（≤20），无法翻到第 2 页：
  - `frontend/apps/desktop/src/views/WorkbenchTodo.vue:72`
  - `frontend/apps/desktop/src/views/ApprovalCcView.vue:89`（待阅列表）、`:111`（抄送已办列表）
  - `frontend/apps/desktop/src/views/ApprovalDoneView.vue:112`（原为 `count` 首位三层，缺 `data.total` 层）
- 同一语义在不同视图里回退顺序各不相同（`WorkbenchToday.vue` 四层、`ApprovalCcView` 三层、`ApprovalDoneView` 另一种三层），没有共享 helper。
- 仍有 `rows.length` 冒充总数的残留（如 `AttendanceApp.vue:590`、三视图的 `total` 兜底），缺真实 `count` 时会显示一个「看起来精确」的页长。
- 前端 `packages/apis/src/index.ts` / `domainFacades.ts` 存在 242 个前端-only 死包装（t373）；`api-coverage-generated.test.ts`（约 130KB）是「调一遍不报错」的生成测试，不是行为验证。

**建议**

1. 新增单点解包 helper（例如 `unwrapPage(response): { rows, total: number | null }`），统一 `data/count/size/total` 读取与 `null` 语义，全仓替换手写回退链。
2. 缺 `count` 时按 `WorkbenchToday.todoCardValue` 口径显示 `20+` / `—`，禁止 `rows.length` 冒充总数。
3. 新端点统一强类型分页 DTO（`{ data, count, size, page }`）；`legacy_success` 只作为兼容层并标 deprecated。
4. 删除前端死包装（分域小步清理），并在 lint/契约测试里禁止新增「后端无对应路由」的 `api.*` 调用。
5. 生成式覆盖率测试仅作烟雾，行为验收用真实挂载（jsdom/Playwright）。

### P0-2 「看起来不舒服」：双视觉体系 + 令牌冲突

**证据**

- `frontend/apps/desktop/src/main.ts:22` `import '@oa4rust/ui'` → `packages/ui/src/index.ts` 顶部 import 旧主题 `./theme/{dark,tokens,modern,ai-tokens,table,list,button}.css`；`:27` 又 import 新体系 `./styles/o2-design.css`。
- `styles/o2-design.css:40` `--warning: var(--color-warning)`，但 `--color-warning` 只定义在旧 `packages/ui/src/theme/dark.css:28`（以及 `:98`）→ 一旦移除旧主题，`--warning` 直接失效。
- 两套 `--space-5/6/8` 数值不同（o2：24/32/48；旧 theme：20/24/32），同页混用会错位。
- `packages/ui/package.json` 仍依赖 naive-ui、unocss，而 `o2-design.css` 注释称桌面端不再使用 Naive UI / UnoCSS → 依赖面与设计面说法冲突。
- 组件使用率：32 个桌面 `.vue` 中仅 2 个用 `<DataTable>`，9 个裸 `<table>`；`PageHeader` 20、`AsyncState` 22、`EmptyState` 21（覆盖率不均）。
- `AttendanceApp.vue` 63 处 `prompt(` 收集写操作参数（ID/日期/状态等），v2 视觉方案明确禁止裸 prompt/confirm。

**建议**

1. 以 `o2-design.css` 为唯一 token 真源：补齐 `--color-warning` 等被引用的旧变量别名，删除 `@oa4rust/ui` 顶部的旧 theme import（或收敛为纯兼容别名层并去冲突数值）。
2. 统一列表组件：裸 `<table>` 全部迁移 `<DataTable>`；写操作从 `prompt()` 迁移到 `FormDialog`。
3. 视觉回归用 Playwright `getComputedStyle` + 截图断言（jsdom 不可观测布局，见既有可行性审计）。
4. 清理 `packages/ui` 的 naive-ui/unocss 依赖声明（若确实不再使用）。

### P0-3 「不是这缺了就是那缺了」：空壳卡片与半成品交互

**证据**

- `WorkbenchToday.vue` 的 `ROLE_CARDS` 含 `schedule/teamTodo/attendance/systemHealth`，但 `cards` 的 `values` 只赋值 `todo/unread/started/notice/pendingContent` → 这些卡片永远显示「—」。**本轮已移除这 4 类无数据源卡片**（员工=4 卡、主管=3 卡、管理员=4 卡、IT=3 卡），并同步契约测试 + 新增「无恒为 — 空壳卡」断言。
- 历史审计多次出现「空壳页/死控件/裁撤路由残留」（本仓已清理大部分，`main.ts` 的 `redirect` 现仅 `/login` 与 `/workbench/today` 两处）。

**建议**

- 空壳卡片要么接真实 query（日程/团队待办/出勤异常/系统健康各有对应域 API），要么不渲染；
- 建「三态组件使用率」门禁（加载/错误/空态），新增视图必须走 `AsyncState`/`EmptyState`。

### P0-4 流程不闭环：自动化调度未接线、写读不对称

**证据**

- 审批自动化 `approval_automation.rs`（静态规则表、幂等键、站内信投递）与 SLA `approval_sla.rs`（可注入时钟、恰好到点不算、幂等键）已存在；缺的是 `TimerRegistry` ticker → `run_timeout_tick` 的调度接线（`docs/work/oa4rust/audits/2026-12-20-004-approval-event-automation-recon.md`）。
- 写读不对称：`task_complete`/`task_reject` 与 `x_task`/`pp_c_taskcompleted` 投影、审批完成后的自动化动作尚未接线。

**建议（最小切片）**

- `timer.rs` ticker 每 N 分钟调用 `run_timeout_tick(client, now, sla, tasks)`；幂等由 `x_message_instant.id` 主键 + `ON CONFLICT DO NOTHING` 承担；无需新表。
- 测试：假时钟三态（恰好到点不提醒、过 1 秒提醒一次、再推进不重复）+ 同 tick 重放只落 1 行。

### P1-1 后端遗留面大：501 / 占位 / 双轨

**证据**

- `NotImplemented` 28 处（转换/预览/PDF、`file_assemble_control` 配置族等 501 面）。
- 3042 条 method+path 路由 vs 桌面实际消费的约 81 个门面方法（约 2.6%）；后端-only 2751 条（t373）。
- `legacy_success` 628 处；`SKIPPED` 773 处。

**建议**

- 建立「活端点清单」（前端真实调用 + OpenAPI 暴露 + 明确保留的集成面），其余标 `deprecated` / 移入 legacy crate；
- 501 端点：要么实现最小闭环，要么下线并同步隐藏前端入口（不能前端仍可点、后端 501）。

### P1-2 安全 / 时区 / 数据一致性

**证据**

- `requires_admin` 已覆盖 POST/PUT/PATCH/DELETE（`shared_http/src/middleware/security.rs:181-182`），当前 0 条 PATCH 路由；历史上曾漏 PATCH，已修复（`:1232` 注释）。
- 无时区 `TIMESTAMP` + 882 处 `NOW()` 依赖数据库会话 UTC（`docs/work/oa4rust/notes/2026-12-21-t999-time-zone-audit.md` 建议连接时 `SET TIME ZONE UTC`）；**本轮已修复**：deadpool 与 SeaORM 两条连接池路径均固定启动参数 `-c timezone=UTC`。
- 测试库自举 schema 与迁移存在漂移风险（t94 已补迁移 127）。

**建议**

- 已落地：deadpool 路径 `pg_startup_options` 与 SeaORM URL 路径 `with_session_timezone` 双路径固定 `-c timezone=UTC`（`shared_db/src/db/mod.rs`），并有纯函数单测；
- `requires_admin` 全方法矩阵测试已锁定 PATCH（`security.rs:1237-1320`），保持即可；
- 测试 schema 与正式迁移同源。

### P1-3 门禁与文档说真话能力不足

**证据**

- `oa4rust/package.json` 的 `"gen-api": "tsx scripts/gen-api.ts"` 指向**不存在**的文件（`scripts/` 只有 `generate-api-tests.ts` 等）。**本轮已删除该坏脚本行**。
- 文档数字漂移：`oa4rust/README.md` 写 96 crates（实测 75）；`docs/projects/oa4rust/01-架构.md` 写 74 crates（实测 75）；`docs/projects/oa4rust/02-模块.md` 写 71 crates、views 189 文件/30 个 `.vue`（实测 240 文件/32 个 `.vue`）、mobile 19 个页面目录（实测 16 目录、`pages.json` 17 条）；`oa4rust/mobile/README.md` 写底部 tabBar 4 项（实测 5 项）。
- `api-coverage-generated.test.ts` 约 130KB 的生成式「调一遍」测试，不验证业务语义。

**建议**

- 文档数字脚本化校验（crate 数、views 文件数、pages 路由数、tabBar 数），CI 漂移即红；
- 契约测试分层：行为断言为主、源码文本断言只保留必要处；
- 修/删失效脚本（本轮已删 `gen-api`）。

## 3. 本轮已落地的修复（16 个文件）

| 文件 | 改动 | 目的 |
|---|---|---|
| `oa4rust/frontend/apps/desktop/src/views/WorkbenchTodo.vue:71-72` | `rawTotal` 四层回退 `data.count → data.total → total → response.count`；注释同步 | 待办分页总数取到后端顶层 `count` |
| `oa4rust/frontend/apps/desktop/src/views/ApprovalCcView.vue:88-89,111` | 同上（待阅列表 + 抄送已办列表两处） | 待阅/已办分页总数正确 |
| `oa4rust/frontend/apps/desktop/src/views/ApprovalDoneView.vue:112` | 同上（原为 `count` 首位三层，现统一四层） | 已办分页总数口径统一 |
| `oa4rust/frontend/apps/desktop/src/views/WorkbenchToday.vue:59-64` | `ROLE_CARDS` 移除 4 个无数据源卡片（`schedule/teamTodo/attendance/systemHealth`） | 消除恒为「—」的空壳卡 |
| `oa4rust/frontend/apps/desktop/src/views/R4.iaPageContent.contract.test.ts` | 同步四角色卡片集合断言 + 新增「数据到位后不出现恒为 — 的空壳卡」断言 | 契约测试与意图一致 |
| `oa4rust/package.json` | 删除指向不存在文件的 `gen-api` 脚本行 | 消除坏脚本 |
| `oa4rust/backend/crates/shared_db/src/db/mod.rs` | 新增 `pg_startup_options` / `with_session_timezone`，deadpool 与 SeaORM 两条连接路径统一 `-c timezone=UTC`；新增纯函数单测 | 882 处 `NOW()` 不再依赖数据库默认时区 |
| `oa4rust/frontend/apps/desktop/src/styles/o2-design.css` | `:root` 补 `--color-warning` / `--color-error` / `--on-brand`，dark 补 `--color-error-glow` / `--color-warning-glow` | 设计令牌自包含，不再依赖旧 theme 注入 |
| `oa4rust/README.md`、`docs/projects/oa4rust/{01-架构,02-模块,03-数据与API,05-环境,10-进度,README}.md`、`oa4rust/mobile/README.md` | 统一为实测口径：75 crate、247 迁移（131 正向 + 116 回滚，最大 129）、240 views 文件 / 32 `.vue`、mobile 16 目录 / 17 路由 / 5 tab | 文档与代码现状一致 |

说明：

- 三个分页视图的 `total` 仍保留 `rows.length` 兜底（类型安全不变），但真实后端信封带顶层 `count` 时优先取真实总数；
- `WorkbenchToday` 改动后：员工 `['todo','unread','started','notice']`、主管 `['todo','unread','notice']`、管理员 `['todo','unread','notice','pendingContent']`、IT `['todo','unread','notice']`；`CARD_META` 里对应条目暂留（后续接真实 query 时可复用）。

## 4. 分阶段优化升级路线

### P0（1–2 周）止血：让数据说真话

- 统一 `unwrapPage` helper + 替换所有手写 `rawTotal` 链；
- 全仓清理 `rows.length` 冒充总数；
- 清 242 条前端-only 死包装（分域小步）+ 禁止新增无后端路由的 `api.*` 调用；
- 验收：待办/待阅/已办/今日概览四页在真实信封下总数与分页一致；无「共 0 条」假象；R498/R613 类契约测试全绿。

### P1（2–4 周）体验统一：一套视觉与组件

- `o2-design.css` 唯一 token 源；补齐 `--color-warning` 等别名；移除 `@oa4rust/ui` 顶部旧 theme import；统一 `--space-*` 数值；
- 裸 `<table>` → `<DataTable>`（9 → 0）；`AttendanceApp.vue` 63 处 `prompt(` 已通过 `localPrompt` → `FormDialog`（见 §7.3 口径修正）；
- Playwright 视觉回归（计算样式 + 截图）；
- 验收：32 个视图 token 命中 100%；无裸 prompt/confirm；列表页统一 DataTable；CI 视觉断言通过。

### P2（4–8 周）流程闭环与后端收敛

- `TimerRegistry` ticker → `run_timeout_tick`（假时钟测试 + 重放幂等）；
- 活端点清单；501 端点实现或下线（前后端同步）；`legacy_success` 逐步替换为新分页 DTO；
- 已落地：`SET TIME ZONE 'UTC'`（连接池双路径）与 `requires_admin` PATCH 防回归测试；待办：迁移/测试 schema 同源；
- OpenAPI 强类型化（现在多为 `serde_json::Value`）+ 全量 method+path conformance；
- 验收：自动化超时提醒幂等可重放；501 清零或有明确 owner/期限；时区/授权测试通过。

### P3（持续）文档与门禁说真话

- 文档数字自动校验；契约测试行为化；生成式覆盖率测试只作烟雾；
- 验收：文档数字漂移 CI 红；坏脚本不存在。

## 5. 风险与明确不做

- 不做：大爆炸式重写、自定义规则 DSL、外部 webhook 签名/重试、UI 规则编辑器、多级升级链（均见 `2026-12-20-004` 的「明确不做」）。
- 风险：前端未运行 vitest/typecheck（`oa4rust/node_modules` 不存在），仅静态核对；`shared_db` 纯函数单测已跑，其余后端测试需 PostgreSQL。
- 数字以 2026-12-27 工作树为准；后续如新增/删除文件需同步文档数字。

## 6. 本轮验证状态（诚实记录）

- 已做：`git diff` 逐行核对（16 文件、109 行新增 / 39 行删除，含本审计文档）；`rg` 复核 `rawTotal` 四层链在三个视图一致；`WorkbenchToday` 卡片键与 `R4` 断言一致；`gen-api` 在仓库内无其他引用；`cargo test -p shared_db --lib db::pool_config_tests` 7/7 passed（含新增 `session_timezone_forced_utc_in_both_pool_paths`）。
- 未做：`pnpm test` / `pnpm typecheck`（缺 `node_modules`）；其余后端测试（需 PostgreSQL）；静态核对不能替代运行时验证，合入前请在装好依赖的环境跑一次前端测试与 typecheck。

## 7. 进度更新（2026-12-27 晚，续做记录）

### 7.1 已落地：P0-1 分页信封单一真源（`unwrapPage`）

- 新增 `oa4rust/frontend/apps/desktop/src/utils/pageEnvelope.ts`（`unwrapPage` → `{ rows, total: number | null }`）：
  - 嵌套 `data.count` 优先于根 `count`，兼容 `data.list/rows/items`；
  - **取不到显式 count/total 时返回 `null`，绝不用 `rows.length` 或 `0` 冒充总数**；
  - 单测 `pageEnvelope.test.ts` 锁定四层回退与 `null` 语义。
- `Pagination.vue` 支持 `total: number | null`：未知时显示「共 — 条」、禁用上一页/下一页；
  单测 `Pagination.unknownTotal.test.ts`。
- 服务端分页视图全部改走 `unwrapPage`（共 9 个）：
  `WorkbenchTodo`、`WorkbenchToday`（todos/started/notices/pendingContent）、
  `ApprovalCcView`（待阅 + 抄送已办 + 独立 count 端点）、`ApprovalDoneView`、
  `DraftBoxView`、`ContentDocumentsView`、`AttendanceApp` 考勤明细、`Personal` 授权列表、
  `AccountManagementView`（去掉自写 `envelopeCount/asRows` 回退链）。
- 「我已办理」办理结果改为消费服务端 `task_status` 真实返回（`completed` 等），不再写死「—」；
  文案如实标注「按结果筛选暂未接入服务端」。
- 删除无调用方且语义错误的死门面 `workbenchService.countStarted`（后端 `/work/count/{credential}`
  把 credential 当 `xcreatorPerson`，恒 0；视图已改用我发起的 work 分页信封 `count`）。
- 仍为**本地分页**（后端一次返回全量、客户端切片）的视图保留 `rows.length` 作为当前集合总数，属如实展示：
  `CollectView`、`ContentFilesView`、`MyTeamView`、`LogViewerApp`、`ContentChannelsView`、`MessageCenterView`。
- 验证：`pnpm exec vitest run` **405 文件 / 2712 用例全过**；`pnpm typecheck` 全过；桌面端 `vite build` 成功。
- 已部署测试服（前端热更）：
  - `faed2b8` → 入口 `index-D_sHkjQx.js`（`web.bak-20261227-164106`）；
  - `d4af76f` → 入口 `index-D3DTyN40.js`（`web.bak-20261227-171151`）；
  - 域名级回环冒烟全部 200，入口 JS 远端/本地 md5 一致。

### 7.2 已落地：outbox 停机 90s 根因修复（`a12a79b`）

- 现象：`systemctl stop oa4rust` 约 90s，日志 `ERROR automation outbox worker 未在排空窗口内退出`。
- 根因：tokio `watch::Sender::send(true)` 在**无接收者**时返回 Err 且**不写入值**。worker 收到停机信号后
  往往先于 `main` 的 `await_outbox_worker_drain()`（HTTP 排空后才 `subscribe()`）退出，`send(true)` 丢信号 →
  main 等满 `DEFAULT_OUTBOX_DRAIN_SECS`（60+30=90s）并误报超时。
- 修复：`automation_outbox.rs` 中 worker 退出、初始 `done=false`、`request_outbox_worker_shutdown` 全部改用
  `send_replace`（无条件写入，之后订阅者立即看到 true）；抽出 `mark_outbox_worker_done` 便于测试。
- 回归单测：`worker_done_is_retained_without_receivers`（无接收者时写入 done=true，晚订阅的 drain 立即返回 true）；
  `cargo test -p processplatform_service_processing --lib t86_drain_tests` 6 passed / 1 ignored（需 PostgreSQL）。

### 7.3 审计口径修正

- P0-4 中「缺 TimerRegistry ticker → run_timeout_tick 调度接线」**已不成立**：`lib.rs` 的
  `TimerRegistry::start_background_with_interval` 已每 tick 调 `run_timeout_tick`（SLA 默认 24h，
  可用 `APPROVAL_TIMEOUT_SLA_SECONDS` 覆盖），并有带库测试覆盖。该条从待办移除。

### 7.4 仍待推进（按优先级）

- P1 视觉统一：**已落地**（`0b4cf3c28`）：4 个裸 `<table>`（`ContentDocumentsView`、`ContentFilesView`、
  `ContentReviewView`、`LogViewerApp`）全部迁至 `<DataTable>`；共享 `DataTable` 补行 Enter/空格键盘语义 +
  新增 `DataTable.keyboard.test.ts`；同步 R15/R23/R521/R523/R539/R565/R607/t988 等契约断言。
  验证：406 文件 / 2714 用例全过、typecheck 全过、vite build 成功，已热更测试服（见 ops §10）。
- P1 `AttendanceApp.vue` 63 处 `prompt(` **口径已修正**：`AttendanceApp.vue:453-455` 将 `prompt` 别名指向
  `localPrompt`（`utils/localPrompt.ts` 封装 `FormDialog`），模板挂载 `<LocalPromptHost />`，并非原生
  `window.prompt`；相关契约 `AttendanceApp.*.contract.test.ts` 与 `localPrompt.contract.test.ts` 已覆盖。
  原「63 处裸 prompt」待办撤销，改为在后续 P2 评估这些 ID/名称录入是否应升级为表单化批量交互。
- P1 旧 theme import 收敛 / `--space-*` 冲突清理：**已落地**（待提交）：`packages/ui/src/index.ts` 移除 7 条旧
  `./theme/*.css` 导入；`o2-design.css` 承接全部 122 个在用 `var(--*)` 令牌、双主题 `color-scheme`、
  完整 `prefers-reduced-motion` 四项 `!important` 守卫、`:focus-visible` 焦点环、`.skip-link` / `.skeleton` /
  `.glass-card` / `.ai-*` / `.o2-btn` / `.o2-table*` 全局类；`--space-*` 统一为 4/8/12/16/20/24/32/40/48/64px。
  同步 `aiDesignTokens`、`reducedMotion`、`colorScheme`、`skipLink` 四条契约指向唯一令牌源。
  验证：`pnpm exec vitest run` 406 文件 / 2714 用例全过、`pnpm typecheck` 全过、`@oa4rust/desktop` 构建成功（入口 `index-CM_0TnwL.css` / `index-D-gPg5LU.js`）。
- P2 后端遗留面：28 处 `NotImplemented`（501）、628 处 `legacy_success`、773 处 `SKIPPED` 收敛与活端点清单；
- P3 文档数字自动校验、契约测试行为化。

### 7.5 已落地：P0 数据闭环修复 + 日历提交回归（`6a28b4cb2`）

- 站内通知生产/消费闭环：后端 `message_assemble_communicate` 新增当前人 `x_message_instant`
  分页/未读计数/已读端点（`instant/notice/paging|unread/count|read`，私有面按 person 归属，
  兼容 `deleted_at`，跨用户已读返回 `updated=0`）；门面 `workbenchService.listNotice/
  noticeUnreadCount/readNotice`；`MessageCenterView` 新增「站内通知」区块与标为已读，
  `WorkbenchToday` 待阅消息/近期消息改读真实投递表。真库测试 `instant_notice_paging_unread_and_read_close_the_loop`
  覆盖 401/归属/分页/未读/跨用户防护/已读。
- 回收站：`recycleService`（`list/resume/permanentDelete/empty`）统一经 `guardEnvelope`，
  `RecycleApp` 改走门面与 vue-query，写后重载服务端列表，不再本地数组过滤；同步更新 R384 契约。
- 头像上传：`Personal.vue` 从 404 的 `POST /person/icon/{person}` 改为真实 `PUT /person/icon`
  multipart 端点，成功后刷新会话与用户资料，并处理 `type:error` 信封。
- 内容审核：退回文案如实说明「撤销发布并恢复草稿」；`listForReview` 待审分页仍为下一轮 P1 项。
- 考勤：申诉审核成功同步刷新申诉列表，列表加载拦截 `type:error`；`appealStatus` 增加 `audited`；
  请假统计卡片保持合法兼容口径。
- 修复前序提交 `7e27dbb8a` 误删的 `POST /calendar/event/create|update|remove` 三行真实写调用，
  以及 `activeCalId` 在 `activeCal` 初始化前求值的 TDZ 问题。
- 验证：`message_assemble_communicate` 真库 98 passed；桌面 `pnpm typecheck` 与 `vite build` 通过；
  全量 vitest 296/298 文件通过（唯一业务失败 `R612` 在重跑时 5/5 通过；`e2e/approval-flow.spec.ts`
  为 Playwright 文件被 vitest 收集，非本轮引入）；已提交并推送 `6a28b4cb2`。
- 仍待推进：内容审核服务端分页、回收站/消息中心新增能力尚未部署到测试服；下一轮继续审计
  搜索导航、文件下载、账号分页、OrgDirectory、MyTeam、日历双轨与考勤直连收敛。

### 7.6 已落地：内容审核分页闭环 + 日历门面收敛（`0270661d6`、`44692ca56`）

- 内容审核服务端分页（`0270661d6`）：
  - 后端 `document_filter_where` 去掉硬编码 `LIMIT 200`，改由 `page_window(page, size)` 校验后真实
    `LIMIT/OFFSET`；`document_filter_paging_u3` 与 `document_filter_paging_manager_u3` 均从路径读取
    `page/size`，`count` 保持过滤后独立 `COUNT(*)`，信封 `size` 返回真实页大小（不再恒 0）。
  - 门面 `contentCenterService.listForReview(query)` 接受 `page/size/keyword/type`，默认仍为 1/50 空 body，
    保持 R15/R80/R91 既有契约；`ContentReviewView` 接 `<Pagination>` 与服务端状态/标题筛选，
    页码越界由 `clampPage` 自纠。
  - 新增真库分页契约 `pagination_limits_rows_and_returns_total_count`，验证两页无重叠、总数与 size 真实。
- 日历门面收敛（`44692ca56`）：
  - 新增 `calendarService`（日历 my/public/detail/create/update/remove、事件 list/create/update/remove、
    月度 filter、关注/管理员元数据、留言读写），全部经 `guardEnvelope` 拦截 `type=error` 假成功；
    `CalendarApp` 零 `api.*` 直连，保持既有端点与请求体形状不变。
  - 同步 3 个钉旧直连写法的契约测试（`R311`/`TDZ`/`R577`）到门面口径。
- 搜索导航复核：`queryview_search` 的 `personList.id` 来自 `x_org_person.id`，与 `/person/detail/{flag}`
  的 `p.id = $1` 同域；`process` 落 `/workbench/todo` 是无独立详情页时的既有回退，不作为断裂点。
- 验证：`cargo check --workspace --tests` 通过；`cms_assemble_control` 469 单测 + R600 3 契约全绿；
  桌面 `pnpm typecheck`、297 文件/1801 用例（排除 Playwright 文件）、`pnpm build` 全过。
- 仍待推进：日历双轨表语义统一（legacy `/calendar/event/*` 与 `calendar_assemble_control` 月度事件）、
  考勤 `AttendanceApp` 直连收敛及 `LIMIT 20` 全量接口分页化、后端 501/占位面收敛。

### 7.7 已落地：公告/设置/个人中心与考勤主链路门面收敛（`ad6197b30` 及后续）

- 公告/系统配置/个人中心（`ad6197b30`）：
  - 新增 `announcementService`、`settingsService`、`personalService`，全部经 `guardEnvelope` 拦截
    HTTP 200 + `type:error` 业务错误信封，避免假成功；`AnnouncementAdmin`、`Settings`、`Personal`
    零裸 `api.*` 业务读写（头像上传的唯一 `api.upload` 属文件传输原语，保留）。
  - 修改密码错误中文化收敛到 `Personal.vue` 的 `onError`，成功回调不再重复判 `type:error`；
    同步 3 个旧 SDK mock 契约补 `ApiError`/`extractErrorMessage` 与 `saveSignature` 门面调用。
- 考勤主链路：
  - 后端 `attendance::list_appeal_records` 去掉硬编码 `LIMIT 20` 全量倾倒，读取 `page/size`
    （默认 1/20，clamp 1..200）执行真实 `LIMIT/OFFSET`，并返回同谓词独立 `COUNT(*)`；
    同步 `r597b_appeal_status_fix` 真库契约调用签名。
  - 新增 `attendanceService` 与 `downloadFacade`；`AttendanceApp` 明细、请假、申诉读写、
    类型开关、统计导出收敛到门面；明细/请假/申诉列表改消费 `unwrapPage` 服务端分页总数，
    不再把页长冒充全量。同步 5 个源码/真挂载契约到门面口径。
  - `ContentFilesView` 下载 base URL 解析收敛到 `downloadFacade.resolveUrl`，移除裸 `api.*`。
- 验证：`attendance` 12 单测 + `r597b` 2 真库契约全绿；`cargo check --workspace --tests` 通过；
  `attendance_assemble_control` 261/264 通过（3 个 `--include-ignored` 老测试在真库下既有失败：
  `test_rule_list_route_accessible`/`test_rule_toggle_route_accessible` 断言已过时的 500，
  `import_checkin_rows_dedups_and_batches` 受库内既有行影响，与本轮改动无关）；
  桌面 `pnpm typecheck`、297 文件/1801 用例（排除 Playwright 文件）、`pnpm build` 全过。
- 仍待推进：`AttendanceApp` 高级配置/游标族剩余约 190 处 `api.*`、`JPushApp` 32 处直连、
  日历双轨表语义统一、后端 501/占位面收敛。

### 7.8 已落地：日历双轨前端收敛（统一到 `cal_event` 读写轨）

- 审计确认：`calendar` crate（`POST /calendar/event/create|update|remove`、
  `GET /calendar/event/list/{calendarId}`）与 `calendar_assemble_control` 的
  `PUT /calendar_assemble_control/event/list/filter` 同查 `cal_event` 表，差异集中在
  权限门与字段投影，而非两套独立数据表；旧双轨表现为「日程管理列表」与「月度网格」调用
  两个不同读端点，且月度网格存在 `LIMIT 200` 截断风险。
- `CalendarApp.vue` 移除 `listMonthEvents` 查询与 `useQuery` 包装，月度网格、当日日程、
  日程管理统一消费 `loadCalEvents()` 的 `calEvents` 状态（后端 `GET /calendar/event/list/{calendarId}`
  按 `CALENDAR_EVENT_PAGE_MAX` 限制并含私有事件可见性门）；写操作成功后仍立即重载同一事实源。
  `calendarService` 同步移除 `listMonthEvents`；错误横幅改直接展示 `calEventsError` 与重试，
  避免旧 useQuery error 与 load error 双轨分叉。
- 同步 5 个契约（`R541`/`t982`/`CalendarApp.tdz`/`R508`）到单一事件源口径，并补齐测试挂载所需的
  `ListLoadError` 组件与日历列表 mock。
- 验证：桌面 `pnpm typecheck`、297 文件/1801 用例（排除 Playwright 文件）、`pnpm build` 全过。
- 仍待推进：后端 `calendar_assemble_control` 事件过滤的 `LIMIT 200` 与权限口径如需对外提供，
  仍应补真分页与归属门；本轮仅收敛桌面端消费口径。

### 7.9 已部署验证：`b0e0b5f45` 前后端到测试服（ops §14）

- 本轮 5 个提交（`0270661d6`、`44692ca56`、`ad6197b30`、`0deea269f`、`b0e0b5f45`）已同步编译部署至测试服：
  Linux release 二进制 MD5 `6191f9d36184852a8cd16981aea31600`，web 入口 `index-DXMCewq_.js` / `index-CM_0TnwL.css`。
- 启动日志 `migrations: 0 applied, 132 already applied (skipped)`、无新增 ERROR/panic；`systemctl is-active` = active，
  `/health` 200 `ok`，`/proc/<pid>/exe` 与远端二进制 MD5 一致。
- 域名级回环冒烟（不回显域名）：`/oa4rust/` 与 6 个 SPA 路由均 200，入口 JS/CSS MD5 与本地一致；
  `/oa4rust-api/health`、`authentication/captcha`、`authentication/who` 200；未登录访问考勤申诉分页端点 401。
- 真实接口冒烟（管理员只读会话，不回显凭据/域名）：考勤申诉分页信封含 `count/size`；
  内容审核 `PUT /document/filter/list/1/size/20` 与 `POST /document/filter/list/1/size/20/manager` 返回真实行；
  `PUT /calendar_assemble_control/event/list/filter` 返回真实事件；站内未读计数 200。
- 回滚与边界见 `docs/work/cross/ops/2026-12-27-001-testserver-redeploy-oa4rust.md` §14；
  未做登录后 UI 全流程 E2E，§7.7/§7.8 遗留项仍需后续推进。

### 7.10 本轮收口（#570 合并后 / 真库验证 / 盘点闭环，2026-12-28）

- 背景（证据）：PR #570 已合入 `origin/main`（合入提交 `64a13e90d`，`t1` 核验）。`origin/main` 的 `ebd57bdb8` 曾意外回退 113 个 oa4rust 文件（净删除 1755 行，导致前端 typecheck 失败、分页/门面/审批/通知等修复丢失）；已在 `ebd57bdb8` 之上恢复：`e767581b0 restore(oa4rust): recover 113 oa files regressed by ebd57bdb8`（精确恢复，保持 laiyipao 变更不动），后续 `8c98f670e fix(attendance): paginate filtered list handlers and harden desktop service facades` 叠加分页与门面收敛。本轮工作在独立 worktree/分支上推进，未改 `main`。
- CI/真库（`t1`，真实执行，不计跳过）：定位并记录 GitHub CI / warnings-gate 失败根因（`cargo fmt`、column-nullability/limit/seeded-route-scan、license/生成物漂移、attendance 真库测试 clamp 矛盾、calendar manager 分支 500）。本地以容器化 PG16（`--network host`，已灌 132 migrations / 386 表；仅键名/占位符，不记真实凭据）+ `rust:1.100.1-bookworm` 执行 `DB_REQUIRED=1` 真库测试：`attendance` 17 passed、`calendar` 61 passed（无 SKIP）。最小修复：attendance `legacy_success` 第三参 `0 → size`；`tests/list_pagination.rs` 按 clamp 口径改写非法 size 断言（calendar `u2.rs` 由 `t4` 提交覆盖，未重复改）。
- 分页与门面收敛（有提交/契约证据）：`693b78dfa`（attendance list handlers 返回请求页长）、`a13cb086f`（attendance 移动端过滤端点恢复真实 `COUNT(*)` 分页）、`cdac621fe`（`t4`，`calendar_assemble_control` `event_list_filter` 管理员分支绑定真库分页 + 真库契约）；`8c98f670e`（分页与 desktop service facades 加固）。`t3`：`AttendanceApp.vue` 裸 `api.*` 全量收敛至 `attendanceService`（计数 0，`api` import 已删除），契约同步（`R611` LEAVE_ENDPOINT_RE、`R593` G7/G8 运行时桩/源码断言/反证改门面）+ `pnpm typecheck` 全绿 + `pnpm --filter @oa4rust/desktop build` 成功 + vitest 全量 2714 passed / 0 failed + biome lint 无新增违规；`domainFacades.ts` 216 方法/68 URL 字面量对照 `backend-registered-routes.fixture.ts` 全部命中。
- 后端活端点盘点与闭环（`t5`/`t6`/`t7`，证据见 `docs/work/oa4rust/audits/2026-12-28-001-oa4rust-live-endpoint-inventory-audit.md`）：分层 R=3,269 / O=3,256 / A=436(431 in O + 5 spec 滞后) / E=15(7 in O + 8 not in O) / B=2,818 / D=0（§1）。501 原始 21 行/12 文件、生产可执行 10 处、4 跳传播 39 路由（仅 1 条前端 LIVE = `POST /file/assemble/control/file/upload`）；按 §2.4 分三类且均有 owner/期限：① 条件 501（`u2_persist_verified` / `u2_att_persist_verified` / `u2_att_download_response`，PgBlobStorage 默认路径不触发；随 #570 真库 CI 补契约）② 真实能力缺口（preview ×2 + html→pdf/image ×2；下一迭代，能力缺口）③ 归属门无条件 501（`correlation_update_job` / `sign_save_task` / `work_v2_terminate ×2`；下一迭代，归属门后缺口/下线入口）；`file_assemble_control` 无 501/无 `legacy_success`（§6，`lib.rs:5177` 过时注释已记录）。`legacy_success` 原始 630 / 生产 617 / 89 文件；70 处分页中页长冒充总数 36（仅 1 条 LIVE=`attendance lib.rs:1809` 移动端过滤列表）、真实 SQL COUNT 33、真实 helper 12、count 字面 0 仅 1（§3）；传播 4 跳 81 路由 / LIVE 3；`file_assemble_control` 7 处页长/0 已定性（§3.6）。HTTP 200+type:error 假成功 1,018 条目（LIVE 92 路由/159 站点；OpenAPI-only 879/1,440），前端 `http.ts` 仅 2xx resolve（§4）。SKIPPED 772 条 / 66 个 `tests_generated.rs`（原因：Session 522 / 不可达 213 / tower 30 / 参数不可解析 7）+ cms 遗留注释 1 条（对应 handler 已实现），属生成式测试占位/测试基建缺口，**非生产 501**（§5）；未将 SKIPPED 计为通过。t6/t7 已推进 correlation/sign 归属门+读回与 terminate_manage 下线入口定性、file upload / CMS / 消息等活端点分页与错误语义收敛（见 t6/t7 输出与 2026-12-28-001）。
- 后端工作区验证（`t8` attempt3，`6a9331061 fix(oa4rust): unblock t8 clippy and attendance real-db ignored tests`，仅 3 文件；**未开浏览器**；`DB_REQUIRED=1`、`CARGO_TARGET_DIR` 指向本地隔离目录、`CARGO_INCREMENTAL=0`、`--offline`，PG `127.0.0.1:55435/oa4rust`）：`cargo fmt --all -- --check` PASS；`cargo clippy --workspace --tests --offline -D warnings` PASS；`cargo check --workspace --tests --offline` PASS；`cargo test -p attendance_assemble_control --offline` 249 passed / 0 failed / 15 ignored（集成 23 passed）；`cargo test -p attendance_assemble_control --offline -- --ignored` 15 passed / 0 failed（含 `rule_list_route_accessible`、`rule_toggle_route_accessible`、`import_checkin_rows_dedups_and_batches`）；`cargo test -p calendar_assemble_control --offline` 61 passed（58+2+1，含 `event_filter_pagination_contract` 真库）；`processplatform_assemble_surface` 定向 `dto_contract_narrow_projections_across_families_match_select` PASS + `surface_correlation_sign_min_closure_lands --ignored` PASS。
- 部署/冒烟（`t2`）：已标记完成但无结构化输出落盘；本节不虚构 P0 冒烟细节。此前已部署验证记录见 §7.9 与 `docs/work/cross/ops/2026-12-27-001-testserver-redeploy-oa4rust.md` §14（占位符脱敏）。
- 未完成/后续（阻塞诚实披露）：501 未清零（剩余按 §2.4 owner/期限跟踪）；`legacy_success` 大面与 200+type:error 假成功（§4 建议前端判 `type==='error'` 或后端改 `Err(AppError)`）未全量收敛；5 条 A−O spec 滞后路由待补 OpenAPI；t2 冒烟证据需补结构化记录；测试服登录后 UI 全流程 E2E 仍未做（延续 §7.9）。
