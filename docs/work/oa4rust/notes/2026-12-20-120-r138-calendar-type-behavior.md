# R138.calendarType：代码插值执行断言 → 真挂载行为断言（t745）

- 来源：note 088 表行 `oa4rust/frontend/apps/desktop/src/views/R138.calendarType.contract.test.ts`（P0）。
- 真实对象：`CalendarApp.vue` 的日程详情「类型 · 负责人」元信息行（`类型：{{ activeCalDetail.calendarType || activeCalDetail.type || '—' }} · 负责人：{{ activeCalDetail.createor || '—' }}`）与 `GET /calendar/calendar/{id}` 读路径。
- Harness：复用 `CalendarApp.business.contract.test.ts` 的挂载方式（jsdom + `createApp`，mock `@oa4rust/sdk` 传输层与 `@tanstack/vue-query` 的 `useQuery` 真实执行 queryFn）。点 `.cal-chip` 选中日历 → 真实详情 GET → 断言 `.cal-meta` 文本。
- 同文件改写，不新增测试文件。

## 逐条判断

| 旧断言 | 判定 | 新断言 |
| --- | --- | --- |
| `renderType({type:'会议'})==='会议'` | 可行为化 | 详情 GET 返回 `{type:'会议',createor:'张三'}` → 元信息含「类型：会议」「负责人：张三」 |
| `renderType({calendarType:'旧分类'})==='旧分类'` | 可行为化 | 返回 `{calendarType:'旧分类'}` → 「类型：旧分类」 |
| `renderType({})===破折号` | 可行为化 | 返回 `{}` → 「类型：—」「负责人：—」 |
| 类型插值 calendarType 优先、type 兜底、破折号收尾（源码 needle） | 可行为化 | 返回 `{calendarType:'旧分类',type:'会议'}` → 「类型：旧分类」（优先级由渲染结果证明） |
| 读路径 `/calendar/calendar/` 与 `activeCalDetail.createor`（源码 needle） | 可行为化 | 选中日历后调用日志出现 `GET /calendar/calendar/cal-1`；负责人来自详情 `createor` 渲染 |
| `CalDetail` 含 `type?: string` 且无 `any` | 不可行为化 | 保留源码断言，理由：类型信息运行时不可观测，由 `pnpm typecheck` 覆盖，保留为声明回归守卫 |

- 内置 mutate 反证元测试：原文件没有。
- 唯一保留的源码断言已写一行理由（测试名内）。

## 注入证明

把元信息行的 `activeCalDetail.calendarType || activeCalDetail.type ||` 改成 `activeCalDetail.calendarType ||`（丢掉 type 兜底）：
- 只有「后端真形状 type …」用例红：`AssertionError: expected '类型：— · 负责人：张三' to contain '类型：会议'`（1 failed | 5 passed）。
- 还原后 `CalendarApp.vue` SHA256 `1D6DDCE5D8E6D47E404750DAEAFA98F440120098ECEE2563763545AF0599D699` 前后一致。

## 格式无关证明

只改空白（成员访问两侧加空格，JS 合法）：`activeCalDetail.calendarType || activeCalDetail.type ||` → `activeCalDetail . calendarType || activeCalDetail . type ||`，`activeCalDetail.createor` → `activeCalDetail . createor`：
- 旧契约（HEAD 版本临时文件运行）：2 failed（「类型插值 calendarType 优先…」「读路径与负责人字段不回退」），4 passed；
- 新行为断言：6 passed。
- 还原后 SHA256 仍为 `1D6DDCE5…D699`。

## 门禁

- 定向：`pnpm exec vitest run src/views/R138.calendarType.contract.test.ts` → 6 passed。
- `pnpm typecheck` → EXIT 0。
- `node scripts/check-docs-integrity.mjs` → 失效 0，EXIT 0。
- 全量按任务要求不跑。

## 改动文件

- `oa4rust/frontend/apps/desktop/src/views/R138.calendarType.contract.test.ts`（同文件改写为行为断言）
- `docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md`（只改该行，标 t745）
- 本 note
