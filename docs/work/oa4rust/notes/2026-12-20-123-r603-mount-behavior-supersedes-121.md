# R603「操作」列中文化：正则方案 → 真挂载行为断言（T754）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/apps/desktop/src/views/R603.logOperationTypeLabel.contract.test.ts`（只改这一份测试）
- 性质：**取代 note 121（t749）的正则方案**。note 121 删掉了 3 条内置变异元测试、把接线断言改成格式容忍正则；
  本轮把剩余的源码断言改成真挂载 `LogViewerApp` 的行为断言（沿用 R521 的挂载 harness）。
- 基底：工作树里 note 121 的最新版本。**没有恢复任何变异元测试**；6 条纯函数用例原样保留。

## 1. 逐条判断（note 121 之后剩下的源码断言）

| 原断言 | 分类 | 处置 |
|---|---|---|
| 模板「操作」列调用 `logOperationTypeText(item.operation_type)`、不得直出原始值（`OP_CELL_RE` / `RAW_CELL_RE`） | 可行为化 | **改行为**：挂载后按表头「操作」取列，单元格恰为 `['创建', 'archive', '—']`（已登记/未登记/空值）。 |
| 脚本 import 了映射函数（import 正则） | 冗余 | **删除**：挂载后渲染出中文即证明它被引入；§3 的格式无关证明正是拿这条 needle 做反例。 |
| CSV 列定义不得改用中文、表头仍原始字段名、导出当前筛选结果 | 可行为化 | **改行为**：点「导出 CSV」并截获 `URL.createObjectURL` 的 Blob 文本，断言含 `operation_type` 与原始值 `create`、不含中文 `创建`。 |
| 「详情」列仍走 `logOperationText`（+ 未收录样式判定） | 混合 | 映射那半 **改行为**：详情列恰为 `['创建文档', 'custom op', '—']`。样式判定（`isLogOperationMapped` 的灰字）**删除**：视觉样式在 jsdom 不可观测，映射语义由 `logOperationText` 的纯函数用例与 R521 覆盖。 |
| 筛选仍按原始 `operation_type` 匹配 | 可行为化 | **改行为**：搜索 `archive` / `create` 各剩 1 行、`zzz-no-match` 剩 0 行。 |

**不可行为化：0 条。** 纯函数 6 条不动。

## 2. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把「操作」列从 `logOperationTypeText(item.operation_type)` 注入回 `item.operation_type`（旧缺陷）：

```
× 「操作」列渲染中文映射：已登记中文、未登记原样、空值「—」，且不直出原始值
AssertionError: expected [ 'create', 'archive', '' ] to deeply equal [ '创建', 'archive', '—' ]
```

还原后 `LogViewerApp.vue` SHA256 前后一致：

```
63651A551129541696467CCEC568399AA652CA094F0F8738BD2C556DCAB6AE31
```

## 3. 格式无关证明（只改引号）

把 `from '../utils/logOperation'` 改成双引号：

- 挂载行为用例仍 **10 passed**（模块解析不看引号风格）；
- 旧的 import needle 命中 **False** ⇒ note 121 保留的那条正则断言在这种情况下必红（这也是 §1 把它判冗余的依据）。

随后还原，SHA 回到 `63651A55…`。

## 4. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/apps/desktop/src/views/R603.logOperationTypeLabel.contract.test.ts` | 0 | 10 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

（按任务要求不跑全量。）

## 5. 边界

- 只改这份测试；产品代码零改动（注入/格式实验后逐字节还原并复核 SHA）。
- 未碰 `.local.keys`，未 git add/commit/push。
