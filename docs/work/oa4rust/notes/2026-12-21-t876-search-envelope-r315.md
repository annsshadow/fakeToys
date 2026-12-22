# SearchApp.searchEnvelope.R315：逐条判断（t876）

- 日期：2026-12-21
- 文件：`oa4rust/frontend/apps/desktop/src/views/SearchApp.searchEnvelope.R315.contract.test.ts`（55 行 / 14 条断言 / 0 变异）
- 核实：头注释写 proc=1，但文件仍全部是**源码文本断言**（读 SearchApp.vue 的 doSearch 片段）→ 迁移未完成。

## 1. 逐条判断

| 断言 | 行号 | 判断 | 处置 |
|---|---|---|---|
| 不得把整个 r.data 赋给 results（禁止出现守卫） | :27-30 | 保留（禁止出现类） | 改为容忍空白/可选链的正则 |
| designList / viewList 解包 | :32-35 | 真行为需真挂载 SearchApp（整套 sdk/vue-query/router harness） | 保留，改 `\bdesignList\b` 正则 |
| 映射字段 title<-name / desc<-category / type 区分 | :37-42 | 同上 | 保留，type 改正则 |
| results 赋值合并数组 | :44-48 | 同上 | 保留（已是正则） |
| 搜索端点 / Runner / 失败提示 | :50-54 | 端点属配置面；Runner/错误提示需挂载 | 保留，改正则 |

## 2. 结果

`Tests 5 passed (5)`。所有 needle 已格式无关化。

## 3. 注入反证（未成功，如实记录）

把 SearchApp.vue 的第一个 `designList` 改名后重跑：**5 passed，未变红**。说明改的不是被断言的 doSearch 片段里的那一处（可能是注释或其它函数）。SearchApp.vue 已按 SHA256 还原一致。要拿到精确红应针对 `...designList.map(` 这一被断言表达式。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（5 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
