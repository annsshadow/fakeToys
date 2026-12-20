# R311 建日历入口：源码文本断言转挂载行为断言（T746）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/views/CalendarCreateEntry.R311.contract.test.ts`（只改这一份测试）
- 判据：沿用 note 083/091。能行为化的改行为；不可行为化的保留并写理由；冗余删除并注明覆盖者。
- Harness：沿用 `R508.calendarCreate.behavior.test.ts` 的 CalendarApp 挂载（`createApp` + jsdom；模块边界替身 `@oa4rust/sdk` / `@tanstack/vue-query` / `vue-router`）。

## 1. 逐条判断（原 6 条）

| 原断言 | 分类 | 处置 |
|---|---|---|
| ① 我的日历区有「+ 新建日历」按钮与 `data-testid`，且是 `<button>` | 冗余 | **删除**：覆盖者 `R508.calendarCreate.behavior.test.ts`（点 `calendar-create-entry` 展开表单，入口必须存在）。 |
| ② 入口点击触发 `calWriteCE`，传 `'calCreate'`；建日历端点仍是 `/calendar/calendar/create`，不得混用 `/calendar/core/entity/calendar/create` | 可行为化 | **改行为**：填表单提交后，POST 清单含 `/calendar/calendar/create`、不含 core/entity 那条；请求体里的 `name` 就是表单值。 |
| ③ 不再用 `prompt`，改可读表单（`calCreateForm`） | 冗余 | **删除**：覆盖者同上（表单展开后至少两个可输入控件，且提交真的发写请求）。 |
| ④ 成功后刷新我的日历并自动选中新日历 | 可行为化 | **改行为**：创建成功后 `/calendar/calendar/list/my` 的 GET 次数 ≥2；新日历 chip 带 `on`（选中态）。 |
| ⑤ 我的日历列表正确解析 `my_calendars` 信封并做数组归一化 | 可行为化 | **改行为**：GET 回 `{data:{my_calendars:[…]}}` 时，服务端名字真渲染出来。 |
| ⑥ 既有读路径与 ai-page 令牌不回退（`/calendar/calendar/list/my`、`/calendar/event/create`） | 混合 | `list/my` **改行为**：挂载期确实 GET 它。`/calendar/event/create` **保留**源码判据：它是日程写端点，行为化要先驱动日程表单，与本族（建日历）无关。 |

**冗余删除 2 条**（①③，覆盖者已注明）；**保留 1 条**（⑥ 的后半，理由已写）；其余 3 条改行为。

## 2. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

删掉创建成功后的 `await loadCalendars('my')`：

```
× 创建请求命中 /calendar/calendar/create（与列表同轨），成功后刷新并选中新日历
AssertionError: 创建成功后没有重新拉我的日历: expected 1 to be greater than or equal to 2
```

还原后 `CalendarApp.vue` SHA256 前后一致：

```
1D6DDCE5D8E6D47E404750DAEAFA98F440120098ECEE2563763545AF0599D699
```

## 3. 格式无关证明（只改引号）

把 `data-testid="calendar-create-entry"` 改成单引号：

- 新行为用例仍 **4 passed**（`querySelector('[data-testid=…]')` 按属性值取，不看引号风格）；
- 旧 needle `toContain('data-testid="calendar-create-entry"')` 命中 **False** ⇒ 旧断言必红。

随后还原，SHA 回到 `1D6DDCE5…`。

## 4. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/apps/desktop/src/views/CalendarCreateEntry.R311.contract.test.ts` | 0 | 4 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

（按任务要求不跑全量。）

## 5. 边界

- 只改这份测试；产品代码零改动（注入/格式实验后逐字节还原并复核 SHA）。
- 未碰 `.local.keys`，未 git add/commit/push。
