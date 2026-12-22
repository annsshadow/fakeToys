# R25.personDetail：逐条判断（t857）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/R25.personDetail.contract.test.ts`（154 行，26 条断言，1 条内存变异）

## 1. 判断汇总

| 断言组 | 行号 | 判断 | 处置 |
|---|---|---|---|
| 三分区语义锚点 + 顺序 + 根 testid | :61-73 | 源码/模板结构断言（jsdom 可挂载但需大量 mock；本轮保留） | 保留 |
| 基本信息按名字段、禁位置拆分、textOrDash 包裹、`?? '—'` 禁出现、textOrDash 空值行为 | :75-89 | 混合：字段 needle 为源码；:87-88 是真行为 | 保留 |
| 反证：textOrDash 退化的**内存变异元测试** | :91-102 | **内存变异元测试** | **删除**，由外部注入证明覆盖（下节） |
| 身份与角色分区字段 | :104-112 | 源码断言 | 保留 |
| 返回分区交互 + 四态（role=alert/status、reload 真调 refetch） | :114-130 | 模板接线断言 | 保留 |
| id 域一致（route.params.id → 门面真调用） | :132-144 | 含真行为（门面调用断言 calls） | 保留 |
| main.ts 路由/redirect 清单 | :146-153 | 配置面断言 | 保留 |

结果：`Tests 6 passed (6)`（原 7 条，删 1 条变异元测试）。

## 2. 外部注入证明（替代内存变异）

把 `utils/display.ts` 的空白判断 `text === '' ? '—' : text` 改成 `text`（随后还原，哈希一致）：

```
× 基本信息按名取自门面数据，禁位置拆分（R11-F1）
Tests  1 failed | 5 passed (6)
AssertionError: 空串必须回退占位: expected '' to be '—' // Object.is equality
```

## 3. 格式无关证明

保留的断言大量使用 `toMatch(/…/s)` 与 `toContain(<字段名>)` 形态（字段名不含排版）；未做「旧 needle 命中 0」的实证（如实说明）。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（6 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
