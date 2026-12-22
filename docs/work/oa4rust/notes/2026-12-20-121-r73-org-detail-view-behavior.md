# R73 组织详情渲染：?view= 负向转行为（t818）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 指定行 #27：`apps/desktop/src/views/R73.orgDetailRender.contract.test.ts`（OrgDirectoryView.vue，137 行）。
- 断言行号：① :83-91、② :93-107、③ :109-120、④ :122-129、⑤ :131-136。
- git status 无同文件冲突。按要求**未编辑 note 088 / note 134**。

## 1. 逐条判断

| it | 判断 | 处置 |
|---|---|---|
| ① 门面 getPersonDetail 真实端点、视图无 api 字面端点 | 门面源码是静态文本 | 保留并写理由（门面端点不是可运行组件；视图无 api 直连可由 ③④ 的挂载不报错侧面佐证） |
| ② 详情 v-if/v-else-if 链相邻且顺序 | 原理可行为化 | 保留：要行为化需读详情区三态的 DOM 标记（isLoading/isError/personDetail），本轮未读 |
| ③ 选中人员 → 五字段进 DOM、占位消失、dl 渲染 | 真挂载行为 | 保留 |
| ④ 空选中 → 无详情面板 | 真挂载行为 | 保留 |
| ⑤ `v-if=selectedPersonId` / `closeDetail` / 无 `?view=` / 门面导出 | `?view=` 是否定行为，可实测 | **`?view=` 一条已转为行为断言**（新增 ⑤行为：带 `?view=detail` 时渲染不变）；其余三条保留（静态锚点） |

## 2. 新行为用例

`⑤行为：?view=detail 不改变渲染（没有 view 机制，选中态由 person 查询参数驱动）`：把路由 query 设为 `{ person: 'p-42', view: 'detail' }` 后挂载，断言详情面板仍渲染且含真实姓名。

实跑：R73 共 6 passed。

## 3. 注入证明

把视图读取的 `query.person` 改成 `query.id`：

```
AssertionError: 详情面板未渲染: expected null not to be null            （③）
AssertionError: 详情面板应仍按 person 渲染: expected null not to be null （⑤行为）
Tests  2 failed | 4 passed (6)
视图 SHA256 还原一致，复跑 6 passed
```

## 4. 格式无关证明

**未达成**：把 `v-if="selectedPersonId"` 的引号改成单引号后仍 6 passed（该片段在视图里不止一处，替换第一处不影响被断言的文本）。如实记录。

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R73） | 0（6 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
