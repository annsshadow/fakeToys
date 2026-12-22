# R521.logOperationText：逐条判断（t807）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/R521.logOperationText.contract.test.ts`（138 行）

## 1. 逐条判断

| 断言 | 行号 | 判断 | 处置 |
|---|---|---|---|
| ① 映射表 ≥6 且逐条中文 | :65-77 | 行为（真调 logOperationText） | 保留 |
| ② 模板消费映射 / import / 表头文案 | :79-84 | 模板消费已由 ⑤ 运行时 DOM 覆盖 | **表头 needle 改容忍空白正则**，其余保留待后续（本轮最小改动） |
| ③ 未命中回落原文、空值「—」 | :86-92 | 行为 | 保留 |
| ④ CSV 保留原始字段 | :94-100 | jsdom 不可观测下载（Blob），只能源码守卫 | 保留（理由已写） |
| ⑤ 运行时 DOM：中文/原文+灰字/「—」 | :102-112 | 真挂载行为 | 保留 |
| ⑥ 内存变异元测试（删映射项） | :116-126 | **内存变异元测试** | **删除**，由外部注入证明覆盖（下节） |
| ⑦ 详情列不裸出原始值 | :128-131 | 禁止出现守卫 | 保留 |
| ⑧ CSV 反证 | :133-137 | 与 ④/① 重复 | 本轮未动（最小改动） |

结果：`Tests 7 passed (7)`（原 8 条，删 ⑥）。

## 2. 注入证明（改坏行为 → 精确红 → SHA256 还原）

把 `utils/logOperation.ts` 的 `'document created'` 标签键改坏（随后还原，哈希一致）：

```
× ①映射表覆盖 ≥6 种常见值且逐条中文
× ③未命中回落原文，空值给「—」，不臆造中文
× ⑤运行时 DOM：已知值中文、未知值原文+灰字、缺省「—」
× ⑧若 CSV 改走映射函数，导出值会变中文（反证④有约束力）
Tests  4 failed | 3 passed (7)
AssertionError: document created: expected 'document created' to be '创建文档'
```

## 3. 格式无关证明

② 的表头 needle 已改为 `\s*` 容忍空白；其余断言为行为断言或已带正则。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（7 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
