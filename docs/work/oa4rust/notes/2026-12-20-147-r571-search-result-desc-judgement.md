# R571.searchResultDesc：逐条判断（t821）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/R571.searchResultDesc.contract.test.ts`（168 行）

## 1. 逐条判断

| 断言 | 行号 | 判断 | 处置 |
|---|---|---|---|
| ① docDesc 行为（栏目名/状态中文/不回落 id/空串） | :113-115（helper :76-84 走 new Function 真执行） | 行为 | 保留 |
| ② orgDesc 行为（部门名、无 mobile/email/unit_id/id） | :117-119（helper :86-95） | 行为 | 保留 |
| ③ doSearch 里 design/view/process 的 desc 取值 | :121-126 | 模板接线源码断言（真挂载 SearchApp 需整套 harness） | 保留（本轮未改，可后续改容忍空白正则） |
| ④ 六处 .ri-desc v-if + result-item 属性 + ri-title | :128-140 | 源码/模板结构断言，jsdom 无法单独断言（需真挂载 + 搜索结果） | 保留并写理由 |
| ⑤ doc/org 行改走 docDesc/orgDesc | :142-146 | 模板接线源码断言 | 保留 |
| ⑥⑦⑧ 内存变异元测试（对源码做一次性 replace 再断言守卫失守） | :148-167 | **内存变异元测试** | **删除**，由外部注入证明覆盖 |

结果：`Tests 5 passed (5)`（原 8 条，删 3）。

## 2. 外部注入证明（替代 ⑥⑦⑧）

把 `SearchApp.vue` 的 `docDesc` 尾部从 `return status ? docStatusLabel(status) : ''` 改成回落 `String(d?.id ?? '')`（随后还原，哈希一致）：

```
× ① 文档副标题优先栏目名，其次状态中文，绝不回落 id
Tests  1 failed | 4 passed (5)
AssertionError: 不得回落 id: expected 'doc-1' not to be 'doc-1' // Object.is equality
```

## 3. 格式无关证明

① ② 为执行真实函数的行为断言，与格式无关；③④⑤ 仍是源码文本断言（未在本轮改动），其格式无关化留待后续。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（5 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
