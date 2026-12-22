# CalendarApp.businessToday：循环不变式转行为断言（t743）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 文件：`CalendarApp.businessToday.contract.test.ts`（85 行）+ 新增 `CalendarApp.businessToday.behavior.test.ts`。

## 1. 逐条判断

| it | 断言对象 | 判断 | 处置 |
|---|---|---|---|
| 1 「本月」循环外 `calendarBusinessToday()` 恰好一次 | calendarCells 源码结构 | **可行为化**（挂载后计数） | **已转换并删除**，覆盖者 = behavior 文件 |
| 2 循环体内不得再调用 | 同上 | **可行为化** | **已转换并删除** |
| 3 循环内消费 businessToday 的 day/month/year | 循环体源码 | 不可行为化（本轮） | **保留**：行为侧还没有断言「今天」单元格高亮，删了就失去语义守卫 |

内置 mutate 元测试：无。

## 2. 新行为用例

`CalendarApp.businessToday.behavior.test.ts`：jsdom + `createApp(CalendarApp)`（mock `@oa4rust/sdk`、vue-query、vue-router），并用 `vi.mock('../utils/calendarGrid')` 包装 `calendarBusinessToday` 计数。

- 断言一次挂载（初始渲染 + 一次响应式更新）总调用 **≤ 2** 次；缺陷实现（循环内调用）实测 **33** 次。

## 3. 注入证明

在「本月」for 循环体内加一行 `void calendarBusinessToday()`：

```
AssertionError: 实际调用 33 次: expected 33 to be less than or equal to 2
Tests  1 failed (1)      INJECTED=1
CalendarApp.vue 还原后 SHA256 一致（restore_equal=True），复跑绿
```

## 4. 格式无关证明

只改空白：`for (let d = 1; d <= daysInMonth; d++) {` → `d++){`：

```
AssertionError: 「本月」for 循环不存在: expected -1 to be greater than -1
（契约红，behavior 用例绿：Tests 1 passed）
```

视图 SHA256 还原一致（format_restore_equal=True）。

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（契约 + 行为） | 0（2 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
| 全量 `pnpm test` | 按任务约定不跑 |
