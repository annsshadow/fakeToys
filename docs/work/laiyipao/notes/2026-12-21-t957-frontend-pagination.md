# t957 · laiyipao 前端分页一致性审计（admin / miniapp 对照后端现口径）

日期：2026-12-21　范围：`laiyipao/admin/src`、`laiyipao/miniapp/src`　类型：work

## 背景与口径

后端现口径（t955/t956 之后）：offset 列表默认 50、上限 200，`offset` 始终生效且
`offset > 25,000` 返回 400（`maxQueryOffset`，深分页改用 keyset cursor）。
前端判据：请求参数与页大小换算一致；不拿固定 limit 当「全量」；total 变化后
不留在不存在的页；超上限有提示而不是等 400；同一筛选不重复请求。

## 取证：所有列表请求的传参

| 调用点 | limit | offset / page | 响应 total 的消费 |
| --- | --- | --- | --- |
| `admin/src/api/index.ts:347-373` `fetchUsers` | 参数或缺省 50 | 参数或缺省 0，始终发送 | `UsersView` 的 `total`、`pageCount`、`canGoNext` |
| `admin/src/api/index.ts:462-485` `fetchBattles` | 参数或缺省 50 | 仅 offset>0 时发送（0 与缺省同义） | `BattlesView.total`，分页器 `cappedTotal(total, 50)` |
| `admin/src/api/index.ts:552-568` `fetchRecomputes` | 参数或缺省 50 | 同上 | `RecomputesView.total`，分页器 `cappedTotal(total, 50)` |
| `admin/src/api/index.ts` `fetchLevels` | 固定 200（t956） | 无 offset | `LevelsView.total`（无分页器，见下） |
| 其余视图分页器（ContentView 4 处、DefensesView 2 处、EconomyView 1 处） | 视图常量 50 | `(page-1)*50` | `cappedTotal(total, 50)` |
| `miniapp/src/api/client.ts:1409-1410` `myBattleHistory` | 调用方 20 | offset 恒 0 + 可选 cursor | `battles.vue` 的 `next_cursor` / `hasMore` |
| `miniapp/src/api/client.ts:1321-1322` `fetchAnnouncements` | 5 / 20 | 无 offset | 首页与公告页直接消费 items |

miniapp 只有这两个分页接口；battles 页 `loadMore` 走 cursor（`battles.vue:993-1005`），
`reload` 重置 cursor（`:472-486`），过滤切换有条号守卫（`:413-414`）。全仓没有
pageSize 选择器，也没有任何调用点传 `limit=0` 期望全量。

## 判定表

| # | 判据 | 结论 | 证据 |
| --- | --- | --- | --- |
| 1 | 是否传 `limit=0` 期望全量 | **一致**：admin 各函数总会传显式 limit；miniapp 无 0；`fetchLevels` 已由 t956 改为显式 200 | 上表；`announcement.go:52-60` 对 0 的定义是「缺省条数」而非全量 |
| 2 | 请求不存在页后是否空白 | **admin el-pagination 视图安全**：Element Plus 在 total 变小时把 current-page 夹到 pageCount **并 emit `current-change`**（`element-plus/es/components/pagination/src/pagination.mjs:237-254`），视图 `@current-change="load"` 因此自动重拉；ContentView/DefensesView 的删除场景另有显式回退一页（`ContentView.vue:483-486,517-518`、`DefensesView.vue:259`）。**UsersView 有缺口**：手写 offset 分页器不经过 el-pagination，total 缩小时 offset 不越界检查，页签显示「第 N / M 页」且 N > M、表格空白 | 见下「修复」 |
| 3 | total 变了页码是否回退 | 同上：el-pagination 视图自动回退；UsersView 修复后回退到最后一页；战报/重算/流水等表只增不减，当前不可达 | 同上 |
| 4 | pageSize 超上限有无提示 | **无此问题**：所有页大小 ≤ 200（50 / 20 / 5 / levels 200），没有可超过上限的入口 | 上表 |
| 5 | 是否重复请求 | **一致**：各视图都有请求序号守卫（BattlesView `loadSeq`、UsersView `listReqSeq`、RecomputesView `loadSeq`、DefensesView/ContentView 同款），miniapp battles 有 `listReqSeq` | 各视图 `seq !== ...Seq` 分支 |

### 记录但未修的低风险项

- `LevelsView` 固定 `fetchLevels` limit=200 且**没有分页器**：关卡总数 > 200 时表格只显示前
  200 条，页签「共 N 关」仍显示真实总数，没有截断提示。t956 已把上限从 50 提到 200；
  要彻底解决需要给关卡表加分页或给章节下拉单独取数，超出「最小面」。
- offset 封顶后的深分页：分页器 total 用 `cappedTotal` 封到 25,050，页签「共 N 条」显示真实
  total，但没有解释「为什么翻不到更早的数据」。`offsetPager.ts:3-13` 已写明这是有意的
  前端先行拦截（避免 400）；加提示属于产品口径，不擅自改。

## 修复（最小面）

`admin/src/views/UsersView.vue` 的 `load()`：拿到响应后计算合法最大 offset
（`total>0 ? floor((total-1)/limit)*limit : 0`），若当前 offset 越界则夹回该值并用新
offset 重拉一次。每次夹取 offset 严格变小，递归必然收敛；请求序号守卫保证旧响应不会
覆盖新结果。

## 先红后绿与注入反证

新增 `admin/tests/UsersView.test.ts`：`total 缩小后 offset 越界：夹回最后一页重拉，不停在「第 N / M 页」的空表`。

| 阶段 | 结果 |
| --- | --- |
| 修复前跑新测试 | **红**：`AssertionError: 越界 offset 必须夹回合法页: expected 100 to be +0` |
| 修复后 | **绿**：UsersView.test.ts 57 passed |
| 注入（删掉夹取块） | **红**：同一条断言 `expected 100 to be +0` |
| 还原 | SHA-256 `FD4F178E096EFD47F557D908BB79D09AFBA2D405BAE85232773F3EFF3C23F569` 与修复后一致 |

## 门禁

| 命令 | 退出码 | 说明 |
| --- | --- | --- |
| `pnpm type-check`（admin） | 0 | vue-tsc 无报错 |
| `pnpm type-check:test`（admin） | 0 | tsc -p tsconfig.vitest.json 无报错 |
| `pnpm vitest run tests/UsersView.test.ts` | 0 | 57 passed |
| `node scripts/check-docs-integrity.mjs`（仓库根） | 见门禁输出 | 本 note 未提交时按未跟踪文件处理 |
| server go test / miniapp 测试 | 不涉及 | 未改服务端与 miniapp 代码 |

## 纪律

未碰 `.local.keys`；未做任何 git 操作。唯一代码改动是
`admin/src/views/UsersView.vue`，测试改动是 `admin/tests/UsersView.test.ts`。
