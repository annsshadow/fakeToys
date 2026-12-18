# 2026-12-19 laiyipao admin 前端逐页可用性排查 round2（t371）

> 范围：只排查/修改 `laiyipao/admin/` 与本文档；未碰 `laiyipao/server/`（t369 赛季后端在改）、未碰其它子项目；未 git add/commit/push。
> 方法：不满足于「页面能打开」，逐路由检查数据表格是否真加载后端分页、按钮/表单是否发正确请求且反馈可读、空态/错误态/只读态、表单校验与错误回填、跳转闭环。先列路由清单，选此前 t31/t32/t48 未深入的页面逐页建「入口→端点→反馈」证据表。

## 1. 路由清单（`laiyipao/admin/src/router/index.ts:12-37`）

11 个后台视图都是 `/admin` 的 children（完整路径带 `/admin` 前缀），`/wiki` 在后台壳外，末尾有 catch-all：

| 完整路径 | name | 视图 |
|---|---|---|
| `/admin/dashboard` | dashboard | DashboardView |
| `/admin/retention` | retention | RetentionView |
| `/admin/levels` | levels | LevelsView |
| `/admin/skills` | skills | SkillsView |
| `/admin/equipment` | equipment | EquipmentView |
| `/admin/users` | users | UsersView |
| `/admin/battles` | battles | BattlesView |
| `/admin/recomputes` | recomputes | RecomputesView |
| `/admin/defenses` | defenses | DefensesView |
| `/admin/economy` | economy | EconomyView |
| `/admin/content` | content | ContentView |
| `/wiki` | wiki | WikiView |

关键结构事实（`src/router/index.ts:15-32,36`）：用户页完整路径是 **`/admin/users`**；末尾 `{ path: '/:pathMatch(.*)*', redirect: '/admin/dashboard' }` 会把任何未知路径吞到看板。

此前覆盖：t31 = Dashboard AI 卡零次反应诚实文案；t48 = Skills/Users/Recomputes/Battles 结构升级；t239/t242 = 全页空/错/载三态矩阵。本轮选未深入的 7 页：Retention / Defenses / Content / Battles / Economy / Recomputes / Levels。

## 2. 逐页「入口→端点→反馈」证据表

端点是 `@/api/index.ts` 到服务端的真实映射；`client.ts` 统一在 401 时跳登录；分页经 `cappedTotal`/`canGoNext`（`utils/offsetPager.ts`，上限 25000）。

| 页面 | 数据入口 → 端点 | 分页闭环 | 写操作/按钮反馈 | 空/错/只读态 |
|---|---|---|---|---|
| **RetentionView** | `onActivated`→`load`→`fetchRetention({from,to})`；`businessToday()` 用 `Intl en-CA` 取 Asia/Shanghai 业务日 | 无（日期区间 + cohort 表） | 纯读页，无写 | `loadError`+ElMessage+finally；`dnText` 区分 Dn 未就绪 |
| **DefensesView** | `load`→`fetchDefenses`；弹窗→`fetchAdminDefenseChallenges`；CSV→`exportDefenseChallengesCsv` | `v-model:current-page` + `:total=cappedTotal`，挑战记录页 50/页 | 删除：`v-if=!isReadonly` + `ElMessageBox.confirm` + 成功/失败 ElMessage；复制 ID 反馈 | `loadError` 持久错误条 + 空态 CTA + 只读隐藏写入口（`DefensesView.vue:15-16`） |
| **ContentView** | 分 tab 独立加载：公告/兑换码/使用记录/审计日志各自 `fetchXxx`；CSV 导出 `getBlob` | 4 处 `v-model:current-page`；筛选结果变小时「启用状态」停用末条回退上一页 | 公告/兑换码表单校验（标题/正文/奖励格式）、提交成功清空+重拉、失败弹后端错误；批量生成防重（R272） | 按 tab 独立错误 toast；空态带 action；复制反馈 |
| **BattlesView** | `load:191`→`fetchBattles`；`openDetail:262`→`fetchBattleDetail`；验真 `submitVerify`→`verifyBattle`；CSV 导出 | `v-model:current-page="page":469`，筛选/导出 | 验真 `v-if=!isReadonly :loading=verifying`（:661）+ 失败 ElMessage（:291）；复制 hash/ID 反馈 | `loadError.value` + `ElMessage.error('战报加载失败…'):211`；空态「清空筛选」:584 |
| **EconomyView** | `load:165`→`fetchEconomy`；`loadOrders:185`→`fetchAdminOrders`；CSV 导出 | 订单页 `v-model:current-page` + `:total=cappedTotal` | 改价/限购/改名/上下架/排序均 `v-if=!isReadonly`（:640-669），价格/限购格式校验（:320,326），失败 ElMessage（:342,370,401） | `loadError`+`:177` 错误条；订单空态「刷新流水」:515 |
| **RecomputesView** | `loadStats:178`→`fetchRecomputeStats`；`loadMode:213`→`fetchRecomputeMode`；`load:248`→`fetchRecomputes` | 台账页 `v-model:current-page="ledgerPage"` + `:total=cappedTotal` | 切档 `switchMode`→`ElMessage.error('切档失败…'):241`；刷新总账带 `:loading=statsLoading`（:491）；CSV 导出 | `loadError`+`:266` 错误条；空态「刷新总账」:593 |
| **LevelsView** | `fetchLevels`（章节选项从首次全量数据推导，不硬编码章数）；波次 `fetchLevelWaves` | 无分页（章节/关键词筛选） | 波次编辑/重建、关卡更新；`v-if=!isReadonly` 隐藏写入口；`ElMessageBox.confirm` | `loadError` 持久错误条 + 三态 + 只读隐藏 |

结论：分页、加载态、错误态、只读态、表单校验在这 7 页均已成型（t239/t242 之后没有伪装空）。**唯一系统性缺口在「跳转用户详情」闭环**。

## 3. 实证缺口：5 页「跳用户详情」被 catch-all 吞掉（已修）

### 现象与根因

`BattlesView` / `EconomyView` / `DefensesView` / `ContentView` / `RecomputesView` 的 `openUserDetail` 一律：

```ts
router.push({ path: '/users', query: { user_id: String(userId) } })
```

意图是跳到用户管理页并携带 `user_id`，让 `UsersView` 挂载时读 `route.query.user_id` 自动开详情抽屉（`UsersView.vue:492-502` 的 `onMounted` 确实实现了这个契约）。但真实路由表里用户页完整路径是 `/admin/users`，`/users` 是未知路径 → 命中 catch-all → 重定向 `/admin/dashboard`，`user_id` 丢失，详情抽屉永远打不开。运营在战报/订单/防线/兑换记录/重算台账里点玩家昵称「没反应」，只能自己去用户管理页搜。

逐处（修复前）：

| 文件:行 | 触发入口 |
|---|---|
| `src/views/BattlesView.vue:159` | 用户列昵称（:527）、详情里玩家昵称（:611） |
| `src/views/EconomyView.vue:250` | 订单玩家昵称（:569） |
| `src/views/DefensesView.vue:25` | 属主昵称（:406）、挑战者昵称（:507） |
| `src/views/ContentView.vue:205` | 使用记录玩家昵称（:1202）、ban_user target（:1324） |
| `src/views/RecomputesView.vue:50` | 台账用户昵称（:645） |

### 为什么此前测试全绿（可证伪的关键）

6 个 view 测试的假路由表写了 `{ path: '/users' }`，与错误代码路径**一致**，于是断言 `currentRoute.path === '/users' && query.user_id === '9'` 全部通过 —— 测的是「假路由表里的 /users」，不是线上真实的 `/admin/users`。测试没覆盖 catch-all 这一段，所以 bug 潜伏至今。

### 可证伪契约测试（新增）

`tests/userDetailJump.contract.test.ts` 复刻真实路由表的关键形状：`/admin/users` 是 `/admin` 的 child + 末尾 catch-all redirect → `/admin/dashboard`，mount 真 `DefensesView` + 真 Element Plus，点击属主昵称后断言落点。

- **修复前 RED**：`AssertionError: expected '/admin/dashboard' to be '/admin/users'`（实测输出，见第 5 节）——证明缺口真实、测试可证伪。
- **修复后 GREEN**：`✓ tests/userDetailJump.contract.test.ts (1 test)`，落在 `/admin/users?user_id=9` 且 query 完整保留。

### 修复

5 个 view 的 `openUserDetail` 统一改为 `router.push({ path: '/admin/users', query: { user_id: String(userId) } })`。同步把 6 个 view 测试 + `R16ReactionTimeline.render.test.ts`（mount BattlesView）的假路由表/断言/描述文字里所有 `'/users'` 更新为 `'/admin/users'`，让假路由表与真实契约一致，防止同类回归。`adminRole.test.ts:50` 与 `UsersView.test.ts:74` 的 `/users` 是自洽的独立契约（不经过 catch-all），保留不动。

## 4. 改动清单

源码（5）：
- `src/views/BattlesView.vue:159`
- `src/views/EconomyView.vue:250`
- `src/views/DefensesView.vue:25`
- `src/views/ContentView.vue:205`
- `src/views/RecomputesView.vue:50`

测试（8）：
- 新增 `tests/userDetailJump.contract.test.ts`（可证伪闭环契约）
- 更新假路由/断言/描述：`BattlesView.test.ts`、`ContentView.test.ts`、`EconomyView.test.ts`、`DefensesView.test.ts`、`RecomputesView.test.ts`、`BattlesView.benchmark.test.ts`、`R16ReactionTimeline.render.test.ts`

## 5. 验证输出

**RED（修复前，新契约测试）**：
```
FAIL tests/userDetailJump.contract.test.ts > t371 跳用户详情…
AssertionError: expected '/admin/dashboard' to be '/admin/users'
Expected: "/admin/users"  Received: "/admin/dashboard"
Test Files 1 failed (1) / Tests 1 failed (1)
```

**GREEN（修复后，9 个定向测试文件）**：
```
✓ tests/userDetailJump.contract.test.ts (1)
✓ tests/BattlesView.test.ts / ContentView / EconomyView / DefensesView / RecomputesView / BattlesView.benchmark / R16ReactionTimeline.render / router.test.ts
Test Files 9 passed (9)  Tests 226 passed (226)
```

**typecheck**：`vue-tsc --noEmit` → `EXIT=0`。

（按要求只跑定向 vitest + typecheck，未跑全量测试。）

## 6. 结论

本轮逐页排查的 7 个页面里，分页/三态/只读/表单校验均健康；修复了 1 个横跨 5 页的高价值闭环缺口（跳用户详情被 catch-all 吞掉），并以可证伪契约测试锁定 RED→GREEN。未发现第二个足以修复的实证缺口；未改 `laiyipao/server/`，未提交。
