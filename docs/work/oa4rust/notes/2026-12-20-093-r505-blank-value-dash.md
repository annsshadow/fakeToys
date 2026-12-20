# R505.blankValueDash：逐条判断与转换（t706）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/contracts/R505.blankValueDash.contract.test.ts`

## 1. 逐条判断

| 用例 | 断言对象 | 判断 | 处置 |
|---|---|---|---|
| ① 空值统一回退「—」 | 直接调用真实 `textOrDash` | 本来就是行为断言 | 不动 |
| ② 人员详情五字段走 textOrDash / 无裸 `?? '—'` | `PersonDetailView.vue` 源码文本 | 空值兜底是模板渲染，行为需真挂载视图（sdk/vue-query/router/session harness）才可观测 → **保留源码断言**，但改成**格式无关正则**（`/\s*/`、引号 char class） | 改为 `toMatch` 正则；`not.toContain("?? '—'")` → `not.toMatch(/\?\?\s*['"]—['"]/)` |
| ③ 反证：把 textOrDash 改成只判 null/undefined 必须失守 | 读 `display.ts` 源码 + 字符串锚点 + `new Function` 执行 | **可完全行为化**：不需要读源码就能证明「朴素实现与真实实现分道」 | 换成纯行为反证：朴素实现 `(v) => v == null ? '—' : String(v)` 对 `''`/`'   '` 不返回 `'—'`，且 `expect(naive('')).toBe(textOrDash(''))` 必抛 |

## 2. 注入证明（改坏行为 → 精确红 → SHA256 还原）

把 `display.ts` 的 `text === '' ? '—' : text` 改成 `text`（随后还原，哈希一致）：

```
× 空值统一回退「—」，数字 0 与布尔不被吞
× 反证：只判 null/undefined 的朴素实现必失守
Tests  2 failed | 1 passed (3)
AssertionError: expected '' to be '—' // Object.is equality
AssertionError: 正断言必须能抓住该实现: expected [Function] to throw an error
```

## 3. 格式无关证明

对 `display.ts` 与 `PersonDetailView.vue` 只做 `biome format --write` 后重跑 R505：**3 passed**（两文件按 SHA256 还原）。
- ③ 现在是**结构性**格式无关（完全不读源码）。
- ② 的正则容忍空白/引号变化；如实说明：本次格式化没有改写那几行，所以没有单独造出「旧 needle 红」的变体来演示（旧精确 needle 会在引号风格变化时红，新正则不会）。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 `vitest run apps/desktop/src/contracts/R505.blankValueDash.contract.test.ts` | 0（3 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git 操作；note 088 只改了 R505 这一行。
