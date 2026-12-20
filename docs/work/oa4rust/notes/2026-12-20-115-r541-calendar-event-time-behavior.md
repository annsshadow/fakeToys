# R541.calendarEventTime：源码断言 → 真挂载行为断言（t725）

- 来源：note 088 / note 110 的 P0 族 `oa4rust/frontend/apps/desktop/src/views/R541.calendarEventTime.contract.test.ts`（表格记 6 条，文件实际 7 个正向 `it` + 4 个变异反证）。
- 真实对象：`CalendarApp.vue`（当日日程面板 + 日程管理面板的 `.event-time`，以及 `loadCalEvents` / `normalizeCalendarEvent`）。
- Harness：jsdom + `createApp` 真挂载；mock `@oa4rust/sdk` 的 `api` 传输层（门面/组件真实执行）与 `@tanstack/vue-query`（`useQuery` 的 `queryFn` 在测试里真实执行）。`flush()` 用 `nextTick` + `setTimeout(0)`：该 app 的依赖解析里没有 `@vue/test-utils`。
- 同文件改写，不新增测试文件。

## 断言映射

| 旧断言 | 新行为断言 |
| --- | --- |
| ① 两处插值都含 `formatBusinessDateTime(`，且不等于 `{{ evt.startTime }}` | 同时渲染当日日程与日程管理，两处 `.event-time` 文本都匹配 `YYYY-MM-DD HH:mm - YYYY-MM-DD HH:mm` 且不含 `T` |
| ② 三种真实输入求值后等于 EXPECTED、无 T/秒/微秒 | 三条 legacy 行经真实面板渲染，逐条等于 `EXPECTED[x] - EXPECTED[x]`，无 `:ss`、无小数秒 |
| ③ 脏值求值回落原串、无 Invalid Date | 三条脏值行渲染为 `dirty - dirty`，整片文本不含 `Invalid Date` |
| ④ 两段 `.event-time` 结构与地点片段（精确字符串） | 渲染结果为 `2026-12-15 09:00 - 2026-12-15 10:00 · 📍3F 会议室` |
| ⑤ legacy snake_case 行归一后取到起止时间，其余键保留 | 真实 `/calendar/event/list/cal-1` 响应 → DOM 时间 `2026-12-15 09:00 - 2026-12-15 10:00` + 标题原样 |
| ⑥ camelCase 行不吞已有键 | camelCase 行渲染为 `2026-11-21 12:22 - 2026-11-21 13:22` |
| ⑦ 源码含 `Array.isArray(r?.data)` / `rows.map(...)`，归一守卫通过 | 真实端点被调用恰 1 次，且 legacy 行经过 `loadCalEvents` 归一后出现在 DOM |

- 不可行为化断言：0 条。
- 内置 mutate 反证元测试 ⑧–⑪：删除。覆盖者 = 下文外部注入证明（改坏 `CalendarApp.vue` 插值 → 精确红 → 还原 SHA 一致）。

## 注入证明

把当日日程的 `formatBusinessDateTime(evt.startTime)` 改成 `evt.startTime`：
只有 ① 红：`AssertionError: expected '2026-12-15T09:00 - 2026-12-15 10:00' to match /^\d{4}-\d{2}-\d{2} \d{2}:\d{2} - \d{4}…/`（1 failed | 6 passed）。
还原后 `CalendarApp.vue` SHA256 `1D6DDCE5D8E6D47E404750DAEAFA98F440120098ECEE2563763545AF0599D699` 注入前后一致。

## 格式无关证明

只改引号/空白：`class="event-time"` → `class='event-time'`，插值改为 `{{  formatBusinessDateTime( evt.startTime )  }} - {{  formatBusinessDateTime( evt.endTime )  }}`：
- 旧契约（临时从 HEAD 取出运行）：5 failed（①④⑨⑩⑪），① 原文 `Error: 两处 .event-time 应各有起止两个插值，实际 0`；
- 新行为断言：7 passed。
还原后 SHA256 仍为 `1D6DDCE5…D699`。

## 门禁

- 定向：`pnpm exec vitest run src/views/R541.calendarEventTime.contract.test.ts` → 7 passed。
- `pnpm typecheck` → EXIT 0。
- `node scripts/check-docs-integrity.mjs` → 失效 0，EXIT 0。
- 未跑全量（按任务要求省时间）。

## 改动文件

- `oa4rust/frontend/apps/desktop/src/views/R541.calendarEventTime.contract.test.ts`（同文件改写为行为断言）
- `docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md`（只改该族一行，标 t725）
- 本 note
