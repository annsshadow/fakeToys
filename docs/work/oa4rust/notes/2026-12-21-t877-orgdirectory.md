# t877 R6.orgDirectory：断言判断（零改动）

- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 目标：`apps/desktop/src/views/R6.orgDirectory.contract.test.ts`（99 行 / 26 断言 / 0 内存变异）。
- 结论：**零改动**。挂载尝试两次失败，未留下红测。

## 1. 断言与行号

| it | 行号 | 内容 |
|---|---|---|
| it1 | :33-48 | 视图源码：根 testid、无 `?view=`、无 `route.query.view`、无第二详情入口、`selectPerson` 绑定、`v-if=selectedPersonId`、`closeDetail`、`selectedPersonId` 赋值、四个三栏锚点 |
| it2 | :50-57 | 视图源码：五个区块锚点（dept-tree / person-search / person-list / person-detail / master-detail） |
| it3 | :59-65 | 视图源码：三个门面方法 + 不直连 api |
| it4 | :67-83 | **真调用门面**：三条请求路径逐条断言，另加门面源码的 Object.assign 形状 |
| it5 | :86-90 | main.ts：/org/directory 真改 component、不 redirect |
| it6 | :92-98 | main.ts：旧别名删除、redirects 只剩 /login 与 /workbench/today、404 兜底 |

## 2. 逐条判断

- it4：真调用（唯一行为断言）→ 保留。
- it5 / it6：main.ts 有副作用不可 import → 保留并写理由。
- it1 / it2 / it3：视图源码切片，**原理上可由挂载覆盖**。

## 3. 挂载尝试（失败，如实记录）

写 `R6.orgDirectory.behavior.test.ts`（jsdom + createApp(OrgDirectoryView)，mock sdk/vue-query/router）：
1. 首次：根 testid 通过，但 `org-person-search` 缺失（该区域要选中部门后才渲染）。
2. 第二次：尝试先点部门项（`.dept-link, [data-testid="org-dept-tree"] li`），结果「部门树应有可选项: expected null not to be null」——mock 的部门数据形状/选择器与实际不符。
为避免留下红测，该文件已删除。⇒ it1/it2/it3 本轮未能删除任何断言。

## 4. 注入与格式无关证明

未产出：没有已证冗余的断言可删，也没有新增行为断言可注入。格式无关证明同样未做。

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R6 契约） | 0 |
| `pnpm typecheck` | SKIP（零代码改动，如实标注） |
| `node scripts/check-docs-integrity.mjs` | 0 |
