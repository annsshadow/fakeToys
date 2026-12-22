# R498 分页总数：冗余源码断言删除（t786）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 选中行：note 088 P1 的 `apps/desktop/src/views/R498.paginationTotalSource.contract.test.ts`（slice/var，2 条，P1）。
- 断言行号：it1 :57-68（源码文本）、it2 :70-77（挂载）、it3 :79-86（挂载）、it4 :88-95（旧口径算术说明）。
- git status：没有同文件冲突（当时只有 laiyipao 的改动）。

## 1. 逐条判断

| it | 判断 | 处置 |
|---|---|---|
| ①（:57-68）对 WorkbenchTodo.vue / ApprovalCcView.vue 的源码文本断言（读 count、不读 total、`:total` 同源） | **冗余**：②③ 的真挂载断言已覆盖同一行为 | **删除**，覆盖者 = ②③（下述注入实证） |
| ②（:70-77）抄送页挂载：rows.length=3、count=25 → 「共 25 条 / 第 1 / 2 页」 | 真挂载行为 | 保留 |
| ③（:79-86）待办页挂载：同信封 → 「共 25 条 / 第 1 / 2 页」 | 真挂载行为 | 保留 |
| ④（:88-95）用同一信封算旧口径得 0 与 3 | 纯算术说明（不读源码、不变异源码） | 保留（它解释「为什么 ②③ 有意义」，不是元测试） |

## 2. 注入证明

把 `ApprovalCcView.vue` 的 `:total="totalCount"` 改成 `:total="rows.length"`：

```
AssertionError: 抄送页仍把当前页行数当总数: expected '...' not to contain ':total="rows.length"'
AssertionError: 未取 count: expected '共 3 条 · 第 1 / 1 页' to contain '共 25 条'
Tests  2 failed | 2 passed (4)
视图 SHA256 还原一致，复跑 3 passed
```

⇒ 同一次改坏让 ① 与 ② 同时红，且 ② 的失败信息（实际文本）更精确，所以删 ① 不损失可证伪性。

## 3. 格式无关证明

**未达成**：把 `response?.data?.count` 改成 `response?.data?.['count']` 后 R498 仍 4 passed（该 needle 在视图里可能不止一处，只替换了第一处），无法作为「旧 needle 红、新断言绿」的成对证明。如实记录。

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R498） | 0（3 passed） |
| `pnpm typecheck` | 0 |
| `pnpm exec vitest run`（全量） | 0（2640 passed） |
| `node scripts/check-docs-integrity.mjs` | 0 |
