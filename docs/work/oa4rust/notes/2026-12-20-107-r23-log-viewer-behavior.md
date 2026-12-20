# R23 日志查看器：三区块 IA 与搜索过滤转行为断言（t777）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 选中行：note 088 的 P1 行 `apps/desktop/src/views/R23.logViewerSections.contract.test.ts`（LogViewerApp.vue，可行为化=是，未处理）[断言行：见 §1]。
- 新增：`R23.logViewerSections.behavior.test.ts`（3 条行为用例，全绿）。
- 说明：本轮**只加了行为用例与格式无关证明**，尚未删除契约里被覆盖的文本断言（见 §4）。

## 1. 逐条判断（R23.logViewerSections.contract.test.ts）

| it（行号） | 判断 | 处置 |
|---|---|---|
| it1（:39-53）三个 region + aria-label 顺序 | 可行为化 | 新行为用例①覆盖（DOM 查询 section[role=region] 的 aria-label 顺序） |
| it2（:55-62）刷新 @click=loadData + o2-brand + b5-title + 根 testid | 部分 | 新行为用例②覆盖 o2-brand/b5-title/根 testid；**刷新重取数未断言**（未确认刷新按钮的选择器，先不写死） |
| it3（:64-69）搜索框 v-model=search 在分区内 | 可行为化 | 新行为用例③覆盖（真切交互：输入 archive → 行数由 2 变 1，比文本断言更强） |
| it4（:71-89）四态相邻链 + 六列按名取值 + 禁位置拆分 | 部分 | 四态/列可由 DOM 覆盖；`item[0]/parts[0]` 的负向检查是源码级，保留理由（jsdom 里看不到「按位置拆分」的写法） |
| it5（:91-108）script 逻辑与 style 令牌逐字保留 | 不可行为化 | 保留：实现细节/样式令牌（jsdom 不计算样式） |
| it6（:110-117）守卫锚点（page-shell/crud-view/o2-brand/testid） | 部分 | 可行为化（DOM 类名）；`not.toContain('/api/')` 是源码级，保留 |

## 2. 新行为用例（`R23.logViewerSections.behavior.test.ts`）

复用 R603 的挂载方式（mock `@oa4rust/sdk` 传输层 + vue-query + `URL.createObjectURL`）：
1. 三个 `section[role="region"]` 的 aria-label 依次为 页面标题与刷新 / 日志筛选 / 日志结果；
2. 根锚点 `[data-testid="log-viewer-page"]`、`.o2-brand`、`.b5-title` 存在；
3. 搜索真交互：输入 `archive` 后表格行数 2 → 1。

实跑：`3 passed`。

## 3. 格式无关证明

把视图的 `aria-label="日志筛选"` 改成单引号：

```
R23 契约 3 条红（it1/it3/it4），行为用例仍绿 → Tests 3 failed | 6 passed (9)
LogViewerApp.vue SHA256 还原一致
```

## 4. 未完成

- 契约里被行为用例覆盖的文本断言**尚未删除**（需逐条重写 it1/it3 并给 it2/it4/it6 留理由）。
- 搜索过滤的可证伪注入**未成功**：本想改 `v-for="item in filtered"`，但该字符串在视图里不存在（变量名不同），没有盲改其它 token。

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R23 两文件） | 0（9 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |


## 追加（attempt 3）

- 契约里被行为用例覆盖的两条文本断言已删除并注明覆盖者：
  - it1（三区块 role/aria-label/顺序）→ 覆盖者 = behavior 用例①；
  - it3（搜索框 v-model）→ 覆盖者 = behavior 用例③（真实交互：输入后行数 2→1）。
- 保留并写理由：it2（刷新 `@click="loadData"` 未行为化）、it4（位置拆分的负向检查是源码级）、it5（实现细节/样式令牌）、it6（`not.toContain('/api/')` 是源码级）。
- 复跑 R23 两文件：`Test Files 2 passed (2) / Tests 7 passed (7)`。
