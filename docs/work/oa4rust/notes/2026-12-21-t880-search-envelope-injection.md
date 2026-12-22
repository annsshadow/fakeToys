# t880 搜索信封 R315：对确切表达式做注入反证（收尾）

- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 目标：`apps/desktop/src/views/SearchApp.searchEnvelope.R315.contract.test.ts`（56 行）。
- 结论：**两条断言现在能精确变红**；零测试改动（本轮只做注入验证）。

## 1. 被断言的确切表达式（doSearch 切片内）

先把 `doSearch()` 函数体按契约同一规则切出来，逐条对照：

| 断言行 | 实际匹配的表达式（SearchApp.vue 的 doSearch 内） |
|---|---|
| `:29-30` 不得整体赋信封 | `results.value = [`（不是 `= r?.data`） |
| `:34-35` designList/viewList | `const designList: any[] = Array.isArray(envelope.designList) ? ...` 与 `const viewList ...` |
| `:39-42` 映射字段 | `...designList.map((d: any) => ({ id: d.id, title: d.name, type: 'design', desc: d.category }))`（viewList 同形，`type: 'view'`） |
| `:46-48` 合并真数组 | `results.value = [` + `...designList.map(` + `...viewList.map(` |
| `:52-54` 不回退 | `api.post('/queryview/search', ...)`（src 级）、`searchRun.run(`（切片内）、`describeListError`（src 级） |

## 2. 注入反证（针对上面那两处，而不是文件里第一个 designList）

| 注入 | 结果 |
|---|---|
| `type: 'design', desc: d.category` → `type: 'designX', desc: d.category` | `Tests 1 failed | 4 passed`（断言 :41 `type: 'design'`） |
| `...designList.map(` → `...designList.flatMap(` | `Tests 1 failed | 4 passed`（断言 :47） |

两次注入后 `SearchApp.vue` 均按原始字节还原，SHA256 前后一致（restore=True），复跑 `5 passed`。

## 3. 未注入项与原因

- `:29-30` 负向（整体赋信封）：可注入（把 `results.value = [` 改成 `results.value = (r?.data ?? []) as any[]`），本轮未做。
- `:52-54` 中的 `api.post('/queryview/search'` 与 `describeListError` 是对整个 src 的正则断言（不在 doSearch 切片内）：要注入得改端点字符串；其中单引号是字面量，**换双引号即会红**（格式敏感），属已知脆弱点，未再动。

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（R315） | 0（5 passed） |
| `pnpm typecheck` | SKIP（零代码改动，如实标注） |
| `node scripts/check-docs-integrity.mjs` | 0 |
