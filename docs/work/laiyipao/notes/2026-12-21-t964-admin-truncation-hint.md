# t964 · admin 列表截断 / 深分页提示（t957 遗留低危 2 条）

日期：2026-12-21　范围：`laiyipao/admin/src`　类型：work

## 背景与口径

t957 前端分页审计留下两条低风险未修：

1. `LevelsView` 固定 `limit=200` 且无分页器，关卡总数 > 200 时表格只显示前 200 条，
   页签仍显示真实 total，没有截断提示 —— 已在 356dd3d53 提交（`LevelsView.vue`
   的 `.truncation-hint` + `LevelsView.test.ts` 两条成对用例）。
2. offset 深分页封顶：分页器 total 用 `cappedTotal(total, pageSize)` 封到 25,050，
   页签显示真实 total，但没有解释「为什么翻不到更早的数据」—— 本轮修复。

产品口径由 captain 拍板：**不新增分页器**，只在数据超过可浏览上界时给出一条
`role=status` 的可见提示，中文风格与现有 UI 一致，并引导用户用筛选缩小范围。

## 取证

`admin/src/utils/offsetPager.ts`（本轮前已提交 isCapped 判定与单测）：

- `MAX_OFFSET = 25_000`；
- `cappedTotal(total, pageSize)` = `Math.min(total, MAX_OFFSET + pageSize)`（非有限 / ≤0 原样返回）；
- `canGoNext(offset, pageSize, total)` = `offset+pageSize<total && offset+pageSize<=MAX_OFFSET`；
- `isCapped(total, pageSize)` = `total > MAX_OFFSET + pageSize`（非有限 / pageSize≤0 返回 false）。

offsetPager 分页点（grep `cappedTotal`）：BattlesView(50)、EconomyView(50)、
DefensesView(50 ×2)、ContentView(50 ×4)、RecomputesView(50)；UsersView 不用
`el-pagination`，但手写分页器同样走 `canGoNext/cappedTotal`。这些视图此前都只
封顶页签数字，**没有任何可见提示**。

## 修复（最小面）

新建 `admin/src/components/OffsetCapHint.vue`：props `{total: number, pageSize: number}`，
`computed(() => isCapped(props.total, props.pageSize))` 为真时渲染

```html
<div class="offset-cap-hint" role="status">数据过多，仅能浏览前 25000 条，请用筛选缩小范围。</div>
```

scoped CSS 复用 warning-light-9/7 告警色（与 `LevelsView` `.truncation-hint` 同款）。
组件是纯展示、零状态，不影响任何分页逻辑或请求参数。

接线（6 个视图、9 个分页点）：在各自 `el-pagination` / 分页工具条之后加
`<OffsetCapHint :total="…" :page-size="…" />`：

| 视图 | 接线位置与参数 |
| --- | --- |
| `RecomputesView.vue` | 台账分页器后，`:total="total" :page-size="LEDGER_PAGE_SIZE"` |
| `BattlesView.vue` | 战报分页器后，`:total="total" :page-size="PAGE_SIZE"` |
| `EconomyView.vue` | 订单分页器后，`:total="orderTotal" :page-size="ORDER_PAGE_SIZE"` |
| `DefensesView.vue` | 防线分页器 + 挑战记录分页器后，`:total="total" / :total="challengeTotal"` |
| `ContentView.vue` | 公告 / 兑换码 / 核销记录 / 审计日志分页器后，四个 tab 各自 total |
| `UsersView.vue` | 手写分页工具条后，`:total="total" :page-size="limit"` |

每个视图仅加一行 import + 每分页点一行组件，不动已有 `cappedTotal` 逻辑。

## 先红后绿与注入反证

新增 `admin/tests/RecomputesView.test.ts` 两条**成对**用例（缺一不可，否则
「永远显示」的实现也会全绿）：

- `total=1_000_000`：`role=status` 提示出现、文案含「仅能浏览前」与「筛选」；
- `total=120`：不出现该提示（不误报）。

| 阶段 | 结果 |
| --- | --- |
| 接线前跑新测试 | **红**：`AssertionError: 封顶后必须给出可见提示，不能让运营以为没有更早的数据: expected undefined to be truthy`（tests/RecomputesView.test.ts:561） |
| 接线后 | **绿**：RecomputesView.test.ts 29 passed |
| 注入（删掉 `RecomputesView.vue` 的 `<OffsetCapHint … />` 行） | **红**：同一条断言 `expected undefined to be truthy`（1 failed / 28 passed） |
| 还原 | SHA-256 `1D6C6C5DA4DDD1CA4BD0F78ACBD34E0CE07DCC44246508C2A7B200B8FA87A575` 与修复后一致 |

## 门禁

| 命令 | 退出码 | 说明 |
| --- | --- | --- |
| `pnpm type-check`（admin） | 0 | vue-tsc 无报错 |
| `pnpm type-check:test`（admin） | 0 | tsc -p tsconfig.vitest.json 无报错 |
| `pnpm vitest run tests/RecomputesView.test.ts` | 0 | 29 passed |
| `node scripts/check-docs-integrity.mjs`（仓库根） | 0 | 58 份 solutions / 67 module 路径 / 51 正文路径 / 18 互链，失效 0 |
| server go test / miniapp 测试 | 不涉及 | 未改服务端与 miniapp 代码 |

## 纪律

未碰 `.local.keys`；未做任何 git 操作。改动文件：新增
`admin/src/components/OffsetCapHint.vue`；修改 `admin/src/views/` 下
RecomputesView / BattlesView / EconomyView / DefensesView / ContentView / UsersView
（各加 import 与提示行）；新增测试于 `admin/tests/RecomputesView.test.ts`。
