# round3 清单 #5/#6/#7 实施前提核实（只读）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 任务：t379（t373 契约对账的 round3 清单，先核实前提再决定是否派实施）
- 性质：**只读**。本文不改任何产品代码/测试，只记录证据与「派实施 / 划掉」结论。
- 背景：t373 发现前端有大量「包装了但 desktop 视图没用到」的死 API；按「不基于错误前提造轮子」原则先核实。

## 结论速览

| # | 项目 | 结论 | 一句话理由 |
|---|---|---|---|
| 5 | `general_assemble_control` 的 `worktime_minutesofworkday` 硬编码 420 | **划掉** | desktop 前端从不调用该端点（全仓 0 命中），是死端点 |
| 6 | `processplatform_assemble_surface` 的 `serialnumber_generate` 空壳 | **划掉** | 前端 0 命中，且后端实现本就是只读查询（无写路径），「连续调用返回同一行」不是缺陷 |
| 7 | a11y 门禁从 2 页扩到 admin 全路由 | **划掉本轮原描述**（前提文件不存在）；如要做另开最小任务 | 仓库里没有 `pages.a11y.test.ts`；oa4rust 的 a11y 覆盖是工具级 jsdom 契约，不是页面级 |

## #5 worktime_minutesofworkday：划掉（死端点）

### 证据

| 事实 | file:line |
|---|---|
| 后端 handler：忽略 `pool`，直接返回 `{"value": 420}` | `oa4rust/backend/crates/general_assemble_control/src/lib.rs:2835-2849` |
| 同一个 handler 挂了两个路径 | `oa4rust/backend/crates/general_assemble_control/src/routes.rs:79`、`:112` |
| 前端全仓无该端点引用 | 见下方搜索命令：`minutesofworkday|minutesOfWorkDay|MinutesOfWorkDay` → **0 命中** |
| 前端唯一与 worktime 有关的包装是另一个端点，且自己标了 @dead | `oa4rust/frontend/packages/apis/src/index.ts:295-296`（`worktimeList` → `/general/assemble/control/worktime/${month}`，注释「后端未注册按月工时列表」） |
| `AttendanceApp.vue` 里的 `workTime: 480` 是页面本地常量，不发请求 | `oa4rust/frontend/apps/desktop/src/views/AttendanceApp.vue:1925` |

搜索命令（可复现，均排除 `node_modules|dist`）：

```powershell
Get-ChildItem oa4rust/frontend -Recurse -Include *.ts,*.vue -File |
  Where-Object { $_.FullName -notmatch 'node_modules|dist' } |
  Select-String -Pattern 'minutesofworkday|minutesOfWorkDay|MinutesOfWorkDay'   # → 无输出
```

### ② 业务上是否需要自定义 WorkTime？

- handler **根本不读库**：值 420 是写死的（上午 09:00-11:30=150 + 下午 13:00-17:30=270），注释自称「种子无 worktime 自定义 → 双侧恒 420」。
- `laiyipao/server` 里也没有 worktime 相关种子（`worktime|work_time|WorkTime` → 0 命中）。
- 即使 seed 将来产生非 420，这个端点也不会反映（它不查 `x_general_assemble_worktime`）——那是**另一个**「实现不读配置」的缺陷，但它只对死端点有意义。

### 判定

前端不调用 ⇒ 按任务规则判为**死端点，划掉**。不建议为它补实现。
（若将来前端真的要用工时，应该先修 handler 去读 `x_general_assemble_worktime`，并同时删掉重复路径之一。）

## #6 serialnumber_generate：划掉（不是缺陷）

### 证据

| 事实 | file:line |
|---|---|
| handler 只做 `SELECT ... FROM PP_C_SERIALNUMBER WHERE xid = $1`，没有 INSERT/UPDATE | `oa4rust/backend/crates/processplatform_assemble_surface/src/serialnumber.rs:8-28`（SQL 在 `:15`） |
| 路由 | `oa4rust/backend/crates/processplatform_assemble_surface/src/routes.rs:565` |
| 前端全仓无引用 | `serialnumber|serialNumber|serial_number` 在 `oa4rust/frontend`（排除 node_modules/dist）→ **0 命中** |
| 生产代码里没有任何对 `PP_C_SERIALNUMBER` 的写（只有 SELECT 与安全测试的表名清单） | `serialnumber.rs:15/38/62/100/134`，`security_gate_tests.rs:1263/1353/1507` |

### ② 「连续调用返回同一行」是缺陷吗？

- 名字叫 `generate`，实现却是**按 id 查一行**的只读查询：没有自增、没有落库、没有事务。
- 全仓也没有任何持久化序号的写路径或业务需求证据（没有 INSERT）。
- 因此「同一 process 连续调用返回同一行」是**只读查询的预期行为**，不是缺陷；真正的问题是**命名与契约误导**（`serial` 路径参数甚至没被使用）。

### 判定

**划掉**。若产品确实需要「生成并持久化序号」，那是一个新功能（要写路径 + 并发/事务/唯一性设计），不应当作 bug 修复；建议单独立项，而不是给死端点补实现。

## #7 a11y 门禁扩面：前提不成立，划掉本轮原描述

### 证据

| 事实 | file:line / 命令 |
|---|---|
| 仓库里**没有** `pages.a11y.test.ts` | `Get-ChildItem -Recurse -File -Filter '*a11y*'`（排除 node_modules）无此文件 |
| 最接近的「2 页」是 augmentor 的 | `augmentor/web/src/components/DataList.a11y.test.tsx`、`augmentor/web/src/pages/DataManagement.a11y.test.tsx` |
| oa4rust 的 a11y 覆盖是**工具级 jsdom 契约**（不是页面级） | 例如 `oa4rust/frontend/apps/desktop/src/utils/labelA11y.contract.test.ts`、`formErrorA11y.contract.test.ts`、`tableA11y.contract.test.ts`、`progressA11y.contract.test.ts` |
| desktop router | `oa4rust/frontend/apps/desktop/src/main.ts:35`（`createRouter`） |
| 路由条目 | 33 条 `path:`（含 redirect/子路由） |
| **admin 页面** | 4 条：`/admin/settings`（Settings.vue）、`/admin/notifications`（JPushApp.vue）、`/admin/announcements`（AnnouncementAdmin.vue）、`/admin/log-viewer`（LogViewerApp.vue）见 `main.ts:207-233` |
| admin 守卫 | `main.ts:253-258`（非 admin 角色重定向到 WorkbenchToday） |

### ② 扩面工作量与桩复杂度

- 没有现成的页面级 a11y 测试框架：需要自己搭「挂载整页 + router + 登录态/角色 + API mock + jsdom」。
- 4 个 admin 页各自 onMounted 就发请求（例如 `AnnouncementAdmin.vue:133` 的 `api.get('/ai/assemble/control/ann/list')`，`:152/:174/:210` 的写请求），**每页都要专属查询/写桩**，还要模拟 admin 守卫的登录态。
- 仓库没有 `axe-core` 依赖（package.json 无 axe），要判 WCAG 违规还需引入依赖或只做结构断言（landmark/标题/label）。
- 粗估：搭框架 0.5 天 + 4 页各 0.25–0.5 天 + 维护；1–2 天量级，且每加一个 admin 页就要加桩。

### ③ 判定

**划掉本轮原描述**（前提文件不存在、且 admin 页只有 4 个、现有工具级 a11y 契约已覆盖大部分机制）。
若要推进，建议另开一个范围明确的小任务，可证伪验收例如：

1. 4 个 admin 路由都能在 jsdom 里挂载（带 admin 角色与最小 API 桩），对每页断言：恰好一个 `main` landmark、`h1` 非空、所有表单控件有可访问名（label/aria-label）。
2. 注入一个缺 label 的控件 → 该页断言必须红（证明断言不是恒真）。
3. 非 admin 角色访问 `/admin/*` 被重定向（main.ts:255-258 的既有行为要有测试）。

## 搜索方法与限制

- 所有搜索都排除了 `node_modules`、`dist`；前端搜索根为 `oa4rust/frontend`，后端为 `oa4rust/backend/crates`。
- 只读：没有启动服务、没有跑前端/后端测试；结论来自源码与依赖清单的静态阅读。
- 行号以本次工作树为准，后续提交可能漂移；实施时以符号名（`worktime_minutesofworkday`、`serialnumber_generate_process_processId_name_name_serial`、`createRouter`）为准。
