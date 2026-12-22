# CalendarApp.business.contract：模板源码断言 → 真挂载行为断言（t733）

- 来源：note 088 表行 `oa4rust/frontend/apps/desktop/src/views/CalendarApp.business.contract.test.ts`（表里记 1 条，文件实际 5 个 `it`）。
- 真实对象：`CalendarApp.vue` 的业务视图结构（头部、范围 tab、月历网格、当日日程、日程管理、R311 建日历入口）。
- Harness：jsdom + `createApp` 真挂载；mock `@oa4rust/sdk` 的 `api` 传输层与 `@tanstack/vue-query`（`queryFn` 真实执行）。`flush()` 用 `nextTick` + `setTimeout(0)`（该 app 无 `@vue/test-utils`）。
- 同文件改写，不新增测试文件。

## 断言映射

| 旧断言 | 新行为断言 |
| --- | --- |
| ① 模板含「工作日历」与 5 个业务区块 `data-testid` | 挂载后头部/范围 tab/月历网格在 DOM；点日期格出现当日日程面板；点日历 chip 出现日程管理面板 |
| ② 模板含 `calendar-grid`/`weekday-row`/`days-grid`/`v-for="cell in calendarCells"`/`day-cell` | 渲染出 `.calendar-grid`、7 个星期头、按周对齐的日期格（≥28 且 7 的倍数），每格有数字日号 |
| ③ `cal-compose` 之后含 `<form>`、`datetime-local`、submit 按钮、当日日程 | 选中日历后真实表单存在：2 个 `datetime-local` 输入 + submit 按钮；点日期后当日日程面板含「当日日程」 |
| ④ 模板含我的/公共日历、`role="tablist"` | 两个 `role="tab"` 文本为「我的日历（1）」「公共日历（0）」；点公共 tab → 真实 `GET /calendar/calendar/list/public` 恰 1 次并渲染「公共日历A」 |
| ⑤ 模板不含 `/api/`；4 个调试 handler 函数不存在；建日历入口/表单在 | 渲染出的按钮文本没有以 `/` 开头的端点按钮；点 `calendar-create-entry` 前无表单、点后出现表单 |
| ⑤（handler 部分） | 保留为源码断言（⑥）：死代码在 DOM 上不可观测，作为防止重新加回调试 handler 的回归守卫 |

- 不可行为化断言：1 条（调试 handler 的函数定义不存在），理由见上，保留。

## 注入证明

把「公共日历」tab 的 `@click="loadCalendars('public')"` 改成 `loadCalendars('my')`：
只有 ④ 红：`AssertionError: expected [] to have a length of 1 but got +0`（1 failed | 5 passed）。
还原后 `CalendarApp.vue` SHA256 `1D6DDCE5D8E6D47E404750DAEAFA98F440120098ECEE2563763545AF0599D699` 注入前后一致。

## 格式无关证明

只改引号/空白：`data-testid='calendar-header'`、`role = "tablist"`：
- 旧契约（临时从 HEAD 取出运行）：2 failed（①④）；
- 新行为断言：6 passed。
还原后 SHA256 仍为 `1D6DDCE5…D699`。

## 门禁

- 定向：`pnpm exec vitest run src/views/CalendarApp.business.contract.test.ts` → 6 passed。
- `pnpm typecheck` → EXIT 0。
- `node scripts/check-docs-integrity.mjs` → 失效 0，EXIT 0。
- 未跑全量（按任务要求省时间）。

## 改动文件

- `oa4rust/frontend/apps/desktop/src/views/CalendarApp.business.contract.test.ts`（同文件改写为行为断言）
- `docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md`（只改该行，标 t733）
- 本 note
