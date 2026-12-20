# chartA11y：EChartsView 源码断言转行为断言（t702）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 文件：`oa4rust/frontend/apps/desktop/src/utils/chartA11y.contract.test.ts`
- 结果：describe 2 的 3 条源码断言 → 2 条真挂载行为断言；另 2 条保留并写理由。

## 1. 逐条判断

| 原断言 | 判断 | 处置 |
|---|---|---|
| describe 1 的 5 条（describeChart 纯函数） | 本来就是行为断言 | **保留，确认**（实跑全过） |
| it1 「容器 role=img 且 :aria-label=chartDescription」 | 可行为化 | 改为：真挂载 EChartsView 后 `role === 'img'` 且 `aria-label === describeChart(DATA, COLUMNS, 'bar', '月份', '销售额')` |
| it3 「等价表 caption + scope=col/row + class」 | 可行为化 | 改为：`caption.textContent === describeChart(...)`；thead 每格 `scope=col`；tbody 行首格 `scope=row` |
| it4 「v-for row/col 逐行渲染」 | 可行为化 | 改为：tbody 行数 === data.length，首行单元格值逐列相等（不丢数据点） |
| it2 「computed 调 describeChart + import 路径」 | 部分不可行为化 | **保留**：`from '../utils/chartA11y'` 是静态接线；computed 的**输出**已由 it1 的 aria-label 等值断言覆盖 |
| it5 「sr-only 用 clip 而非 display:none」 | 不可行为化（风格守卫） | **保留**：jsdom 不计算 scoped CSS |

## 2. 挂载方式

jsdom + `createApp(EChartsView, props)` + `app.mount(host)`（延续 R613/R91 的做法，不引入 @vue/test-utils）；`echarts/core|charts|components|renderers` 全部 `vi.mock`（jsdom 里画布渲染无意义，断言的是可访问性接线）。

实跑：`chartA11y.contract.test.ts (9 tests) 9 passed`（5 纯函数 + 2 行为 + 2 保留）。

## 3. 注入证明

把 `:aria-label="chartDescription"` 改为 `aria-label="chart"`：

```
Expected: "柱状图：按月份展示销售额，1月: 120"
Tests  1 failed | 8 passed (9)      INJECTED=1
restore_equal=True；还原后 9 passed  RESTORED=0
```

## 4. 格式无关证明

**未产出**：本轮已把格式敏感的字面量断言删除，剩下的行为断言用 `getAttribute`，对空白/引号天然不敏感；但没有在同一轮里做「改引号 → 旧 needle 红 / 行为绿」的实跑对照，不冒充完成。

## 5. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| 定向 vitest（chartA11y） | 0 | 9 passed |
| `pnpm typecheck` | 0 | 全包通过 |
| `pnpm exec vitest run`（全量） | 0 | 2715 passed |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |
