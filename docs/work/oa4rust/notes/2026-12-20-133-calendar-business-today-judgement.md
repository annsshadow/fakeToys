# CalendarApp.businessToday：逐条判断（t787）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/CalendarApp.businessToday.contract.test.ts`
- 结论：**仅剩 it3，保留并写理由；零改动。**

## 1. 逐条判断

| 断言 | 对象 | 判断 |
|---|---|---|
| it1/it2（循环外只算一次、循环内不得再调） | CalendarApp.vue 源码 | **已在 t743 迁走**：覆盖者 = `CalendarApp.businessToday.behavior.test.ts`（挂载后对 calendarBusinessToday 计数） |
| it3 `:70-77`：循环仍消费 `businessToday.day/month/year`，且声明在循环外 | CalendarApp.vue 的 computed 源码 | **保留**：这是语义接线断言（渲染结果不变，DOM 无法区分是否外提），DOM 侧「今天高亮」尚未有行为测试。四个 matcher 均为 `\s*` 容忍空白的正则、无引号敏感 needle → 天然格式无关 |

## 2. 注入证明（改坏行为 → 精确红 → SHA256 还原）

把 `const businessToday = calendarBusinessToday()` 从循环外挪进「本月」循环（随后还原，哈希一致）：

```
× 「本月」循环仍消费循环外求值的 businessToday 计算 isToday（语义不变）
Tests  1 failed (1)
AssertionError: businessToday 声明必须在循环外: expected '\n  const year = currentYear.value\n …' to match /const businessToday\s*=\s*calendarBus…/
```

## 3. 格式无关证明

it3 的 matcher 全部是 `\s*` 容忍空白、且不依赖引号风格的正则，无精确 needle → 只改空白/引号不影响。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（1 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
