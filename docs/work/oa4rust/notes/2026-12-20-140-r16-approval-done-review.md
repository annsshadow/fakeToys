# R16.approvalDone 契约判断（t870）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 目标：`apps/desktop/src/views/R16.approvalDone.contract.test.ts`（150 行 / 51 断言 / note 152 标「1 内存变异」）。
- 结论：**零改动**。

## 1. 断言与行号

| it | 行号 |
|---|---|
| it1 一页一职责（三区块 testid 与无待办/审批控件） | :24-33 |
| it2 走 `approvalTaskService.listDone`、端点参数化、空态/占位 | :35-44 |
| it3 结果筛选真实消费（resultFilter → appliedResult → matchResult） | :46-56 |
| it4 时间筛选真实消费（timeOrder → sortedDone） | :58-67 |
| it5 三字段按名取值、openFlow 本页展开、只读 | :69-79 |
| it6 main.ts 路由 | :81-91 |
| R16b 流转展开族 | :93-127 |
| R16b 关闭/只读 | :128-141 |
| R16b-F2 结果筛选禁用态 | :142-150 |

## 2. 关于「1 内存变异」

实测该文件只有一处 `.replace(`：`:12 const normSrc = (s) => String(s).replace(/\s+/g, ' ').trim()`。这是**空白归一化**，不是源码变异。⇒ note 152 里的「1 内存变异」是脚本误判（该 note 自己也写了脚本会漏判/误判），本族没有元测试需要删除。

## 3. 逐条判断

- it1：源码切片（三区块子串、无 checkbox、无 approve/reject 调用）。
- it2：源码切片 + 门面源码。
- it3-it5：源码切片（computed 块、模板）。
- it6：main.ts（不可 import）。
- R16b 族：源码切片。

所有这些都指向 `ApprovalDoneView.vue` / `main.ts` / `domainFacades.ts` 的文本；要行为化需要为 ApprovalDoneView 搭完整挂载 harness（sdk/路由/查询/mark-read 等），并在文件内逐条重写 51 条断言。本轮没做到。

## 4. 本轮尝试（失败，如实记录）

试写了 `R16.approvalDone.behavior.test.ts`（jsdom + createApp(ApprovalDoneView)，mock sdk/vue-query/router），首个断言就失败：`列表区块缺失: expected null not to be null`（对 `[data-testid="approval-done-list"]` 与 `.approval-done-list` 都查不到）。为避免留下红测，该文件已删除。

## 5. 注入与格式无关证明

未产出：没有已证冗余的断言可删，也没有新增行为断言可注入。

## 6. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R16 契约） | 0 |
| `pnpm typecheck` | SKIP（零代码改动，如实标注） |
| `node scripts/check-docs-integrity.mjs` | 0 |
