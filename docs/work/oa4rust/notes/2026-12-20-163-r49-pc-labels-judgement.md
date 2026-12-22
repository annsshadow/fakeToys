# R49.pcLabels：导航源码断言改数据断言（t862）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/packages/ui/src/components/R49.pcLabels.contract.test.ts`（82 行 / 9 条断言 / 0 变异）

## 1. 核实「已迁移」并逐条判断

头注释说已迁移，但实际仍在读 `pcPrimaryNav.ts` / `main.ts` 的源码文本。逐条：

| 断言 | 行号 | 判断 | 处置 |
|---|---|---|---|
| 7 个导航项的新 label 存在、旧 label 归零 | :42-48 | **可行为化**：`pcPrimaryNav.ts` 导出 `pcPrimaryNavGroups` 真实数据 | 改为 `item(path).label` 的 `toBe` 断言 |
| 账号管理 label 稳定 | :50-52 | 同上 | 改为数据断言 |
| 六域路径全集 + 裁撤路径不出现 | :54-65 | 同上 | 改为 `allItems.some(...)` 断言 |
| 页头 meta.title 同步 | :68-81 | 不可行为化：`main.ts` 有启动副作用不能 import | 保留源码断言，正则容忍空白并注明理由 |

无内存变异元测试。结果：`Tests 4 passed (4)`。

## 2. 外部注入证明（改坏行为 → 精确红 → SHA256 还原）

把 `pcPrimaryNav.ts` 里 `/approval/done` 的 label 前面加 `X`（随后还原，哈希一致）：

```
× 按唯一权威模型逐项断言新 label 存在且旧 label 归零
Tests  1 failed | 3 passed (4)
AssertionError: /approval/done 未使用新文案 已办: expected 'X已办' to be '已办' // Object.is equality
```

（第一次注入把 label 改成它原本的值，等价所以仍绿；已按真实值重做。）

## 3. 格式无关证明

导航侧改为对导出数据断言，与源码格式完全无关；页头侧用 `\s*` 正则。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（4 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
