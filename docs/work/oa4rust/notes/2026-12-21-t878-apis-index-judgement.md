# packages/apis index.test.ts：核实与收口（t878）

- 日期：2026-12-21
- 文件：`oa4rust/frontend/packages/apis/src/index.test.ts`（20 行 / 1 条断言 / 0 变异）

## 1. 核实「已迁移 proc=1」

基本成立：①②④ 已在 t831/t833 迁走（文件头注释写明覆盖者 = `index.behavior.test.ts` 的真调用断言）。**仍剩 1 条源码断言 ③**：全仓负向扫描（api 调用的 URL 字面量里不得残留 `:param` 命名占位）。

## 2. ③ 的判断与处置

- 类型：「禁止出现」守卫，对象是整个 `index.ts` 源文本。
- 能否行为化：行为侧只覆盖已调用的端点；要全量行为化需枚举全部门面方法与参数并逐个调用（等于复制路由表），成本远大于收益。
- 处置：**保留**，并把正则改为**格式无关**（`api\.(?:get|post|put|delete)\s*\(\s*['"]…`，容忍方法名与括号、引号之间的空白/引号风格）。理由写进文件内注释。

## 3. 注入证明（改坏行为 → 精确红 → SHA256 还原）

在 `index.ts` 末尾临时加 `export const _probe = () => api.get('/probe/:id')`（随后还原，哈希一致）：

```
× does not leave named path parameters in request URL literals
Tests  1 failed (1)
AssertionError: expected '// Copyright (C) 2026 annsshadow\n// …' not to match /api\.(?:get|post|put|delete)\s*\(\s*[…/
```

## 4. 格式无关证明

③ 已用 `\s*` 与 `['"]` 容忍空白与引号风格；行为侧（index.behavior.test.ts）与本文件无关。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（1 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
