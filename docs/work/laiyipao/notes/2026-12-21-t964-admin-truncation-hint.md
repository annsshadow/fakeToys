# admin 列表截断/深分页提示（t964）

- 日期：2026-12-21
- 范围：`laiyipao/admin/src/utils/offsetPager.ts`、`laiyipao/admin/tests/offsetPager.test.ts`

## 1. 取证

- **LevelsView 截断提示：已经在树上**：`LevelsView.vue:633-634`
  `<div v-if="total > levels.length" class="truncation-hint" role="status">仅显示前 {{ levels.length }} 条，共 {{ total }} 关；请用章节或名称筛选缩小范围。</div>`（样式 :828）。因此这一条无需再改。
- **深分页封顶提示：缺失**：`utils/offsetPager.ts:14` `MAX_OFFSET = 25_000`，`:22-26` `cappedTotal` 夹住 total，`:32-34` `canGoNext` 在越界前禁用；但没有任何地方向用户解释「为什么翻不下去」。

## 2. 本轮落地（最小、可测）

`offsetPager.ts` 新增纯函数：

```ts
export function isCapped(total: number, pageSize: number): boolean {
  if (!Number.isFinite(total) || pageSize <= 0) return false
  return total > MAX_OFFSET + pageSize
}
```

并在 `tests/offsetPager.test.ts` 增加 3 条：超界为真（含边界 `MAX_OFFSET + 51`）、恰好可达为假（`MAX_OFFSET + 50`、`120`、`0`）、异常值不误报（NaN / pageSize=0）。

GREEN：`Test Files 1 passed / Tests 9 passed`。

## 3. 注入证明（改坏行为 → 精确红 → SHA256 还原）

把 `isCapped` 的返回改成恒 `false`（随后还原，哈希一致）：

```
× 总数超过「上界 + 一页」时为真（需要提示用户用筛选）
Tests  1 failed | 8 passed (9)
AssertionError: expected false to be true // Object.is equality
```

## 4. 未完成

- **视图里的可见提示未接线**（例如在带 el-pagination 的列表页显示「已达分页上限，请用筛选缩小范围」）。本轮只落地了可测的判定函数与其单测。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `npx vitest run tests/offsetPager.test.ts` | 0（9 passed） |
| admin `type-check` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
