# t68：laiyipao server 原子商城批量重排 + 货币白名单注释对齐

- 任务：t68（laiyipao-dev），复核：t69；t82 收口（复核 t83）
- 范围：`laiyipao/server`（未改 admin/miniapp 源码）
- 时间：2026-12-22
- 工作区：`D:\WORKSPACE\fakeToys`（分支见提交记录；共享树含他人未提交改动，本任务只 add 本人文件）

## 1. 现象与依据

### 1a. 商城排序是两次非原子 PUT

- `laiyipao/admin/src/views/EconomyView.vue:357-384` 的 `moveShopItem` 依次
  `await updateShopItem(row.id, { sort_order: target.sort_order })`，
  再 `await updateShopItem(target.id, { sort_order: row.sort_order })`。
- 服务端此前只有单条 `PUT /admin/shop/:id`（`laiyipao/server/internal/httpapi/routes.go:426`）。
- 第二次请求失败时第一件已经落库：两件商品拿到相同的 `sort_order`，
  顺序错乱，且 UI 只看到一次报错，不知道已经生效了一半。

### 1b. 货币白名单注释与代码不一致

- `laiyipao/server/internal/service/service.go:1345` 原注释：三种道具「**唯一**途径都是商城（签到/任务/成就/兑换码都不发）」。
- 代码事实：兑换码 `redeemRewardCurrencyOK`（`laiyipao/server/internal/service/adminapi.go:1503-1508`）、
  邮件附件 `isWalletKey`（`laiyipao/server/internal/service/mail.go:58-64`）、
  后台 `AdminGrantCurrency`（`laiyipao/server/internal/service/stats.go:951` → `grantWallet` `service.go:1037-1057`）
  都共用 `walletColumns ∪ walletTokens`。admin `laiyipao/admin/src/utils/currency.ts:3-9` 已按代码对齐。

## 2. 改动

### 2a. 新增 `PUT /admin/shop/reorder`

- `laiyipao/server/internal/service/adminapi.go`：`AdminReorderShopItems(ctx, ids, audit...)`。
  - 入参校验：非空、≤500、正整数、无重复（否则 `ErrBadInput`）。
  - 单事务：`SELECT id, category, sort_order FROM shop_items WHERE id = ANY($1) ORDER BY id FOR UPDATE`
    （固定锁序防并发重排互相死锁）→ 缺行 `ErrNotFound`，跨分类 `ErrBadInput` →
    把这一组原有的 `sort_order` 值按新顺序重新分配 → 审计与业务同事务。
  - 只重排给定的一组值：其它分类行的全局位置完全不动。
  - category 原样回显（含空串）：空串是合法数据值（列 NOT NULL、无 CHECK），不是「未设置」哨兵；
    实现用 `hasCategory` 布尔标记，`[空分类商品, 其它分类商品]` 会正常报 `ErrBadInput`，
    同一空分类组内重排允许且响应 `category` 为 `""`（`TestAdminReorderShopItemsEmptyCategoryIsNotASentinel` 钉住）。
  - 审计：`action = reorder_shop_items`，`target = category`，`detail = {before, after}`。
  - 成功后 `shopCache.flush()` + `economyCache.flush()`（与单条更新同理）。
- `laiyipao/server/internal/service/adminviews.go`：响应 `AdminShopReorderResp{category, ids, sort_orders}`。
- `laiyipao/server/internal/httpapi/handlers_admin.go`：`adminReorderShop`（坏 JSON → 400 `bad_json`）。
- `laiyipao/server/internal/httpapi/routes.go`：`adm.Put("/shop/reorder", requireWritable(), s.adminReorderShop)`
  **注册在 `/shop/:id` 之前**（否则 `reorder` 会被当成 id）。旧单条端点保留不变。
- `laiyipao/server/internal/apitypes/apitypes.go`：登记 `AdminShopReorderResp`（tygen 注册表）。

### 2b. 注释对齐

- `laiyipao/server/internal/service/service.go`：发放面注释改为「不止商城」，明确列出兑换码/邮件/后台发放三条共用路径。
- 新增 `laiyipao/server/internal/service/wallet_currency_whitelist_test.go` 钉住：
  两组白名单的精确集合、互斥、四条路径（邮件/兑换码/商城 payload/后台）一致认同一组键、
  `equipment_<id>` 只对商城 payload 合法、拼错的名字一律拒绝。

## 3. admin 接入的最小契约（只读核对，未改 admin）

```
PUT /api/v1/admin/shop/reorder        （Bearer admin/ops；readonly → 403 role_not_writable）
Body:     {"ids": [3, 1, 2]}          // 新顺序；同一分类、无重复、≤500、全部存在
200:      {"category":"currency","ids":[3,1,2],"sort_orders":[10,20,30]}
400:      bad_json  请求体不是合法 JSON
          bad_input ids 为空/重复/非正/跨分类
404:      not_found  任一 id 不存在（整个请求不生效）
```

接入方式：`moveShopItem` 把两次 `updateShopItem` 换成一次重排请求（新顺序 = 目标位置插入后的分类内 id 列表），
成功后 `load(true)`。响应类型由 tygen 生成到 `admin/src/api/types.gen.ts`（`AdminShopReorderResp`），
客户端函数按 `admin/src/api/index.ts` 的 `api.put` 约定写即可。

## 4. 验证（命令与实际结果）

环境：Go 1.26.3 + 模块缓存里的 go1.26.12 工具链；PostgreSQL 16（Docker `lai-t61-pg`，127.0.0.1:55470）。

| 命令 | 结果 |
| --- | --- |
| `go build ./...`（laiyipao/server） | 通过 |
| `go vet ./internal/service ./internal/httpapi` | 通过 |
| `go test ./internal/service -run 'TestAdminReorderShopItems' -count=1 -v` | 3/3 PASS（先红：编译期方法不存在；后绿） |
| `go test ./internal/service -run 'TestWalletCurrencyWhitelistsStayConsistent|TestAdminReorderShopItems' -count=1` | ok（13.5s，白名单与重排用例同批通过） |
| `go test ./internal/httpapi -run 'TestE2EAdminShopReorder' -count=1 -v` | PASS（坏 JSON 400、路由优先级 404、readonly 403、成功 200 + 落库 + 看板顺序 + 审计） |
| 全量 `go test ./internal/httpapi`（隔离 worktree：HEAD 10ad5f587 + 本人 11 个文件副本；库 `t68_full_check` 迁移+灌种） | **ok 570.583s，0 FAIL** |
| t82：`go test ./internal/httpapi -run 'TestEveryRouteHasClientCaller|TestEveryExemptionIsJustified' -count=1` | PASS（admin 954e9951f 已接入后删除豁免） |
| t82：`go test ./internal/service -run 'TestAdminReorderShopItemsEmptyCategoryIsNotASentinel|TestAdminReorderShopItemsConcurrentPermutations' -count=1 -v` | 先红后绿：空串用例先 `空分类 + 正常分类应 ErrBadInput，实际 <nil>`，修复后 2/2 PASS（合计 10.4s，并发用例 2.8s）；并发 8 轮无重复/无丢失/无死锁 |
| t82 反证注入：UPDATE 参数 `sorted[i]` 改为 `sorted[i]+1` 后跑并发用例 | FAIL（`sort_order 多重集被破坏`），还原后 PASS |
| t82 全量 `go test ./internal/httpapi`（隔离 worktree：HEAD 954e9951f + 本人 3 个文件副本；库 `t82_full_check` 迁移+灌种） | **ok 711.346s，0 FAIL** |

无 PG 时并非一律 Skip（t82 实测修正）：
- `newE2E`（httpapi 夹具）：测试库不可达 → `t.Skip`，并打印建库/迁移/灌种步骤。
- `scratchdb.DSN`（`openScratchService`、`e2eScratchDB` 都经由它）：管理库不可达 → `t.Fatalf`；
  只有「没有 CREATEDB 权限」→ `t.Skip`（`ErrNoPermission`）；建库后迁移/种子失败 → `t.Fatalf`。
- 所以带库的 service/e2e 用例在没有 PG 时会**红**，不会假装通过；本轮复用 Docker `lai-t61-pg`（127.0.0.1:55470）。

## 5. 遗留风险

- `sort_order` 仍是全局单列（没有商城/分类维度）：本次只保证同一组内原子交换，
  跨分类的全局显示顺序靠客户端分组，未改数据模型；是否改为分类内排序见 §6 调研。
- 响应里 `ids`/`sort_orders` 长度一致但未做分页；500 上限是防止一次锁住整表。
- 审计 `target` 用分类名而不是 id 列表：详细映射在 detail 的 before/after 里。
- admin 已于 954e9951f 接入新端点；t82 已删除 t68 临时加的 `KNOWN_UNSERVED` 豁免
  （`laiyipao/server/internal/httpapi/route_consumption_test.go`），`TestEveryRouteHasClientCaller` 重新全绿。

## 6. sort_order 全局单列模型：调研与建议（t82 低危④，未实施迁移）

现状：
- `shop_items.sort_order INTEGER` 是全局单列（migrations/00006_economy.sql:54+），没有 `(category, sort_order)` 唯一约束。
- 玩家商城与后台都先按 category 分组、再在组内 `ORDER BY sort_order, id`；重排只重分配同组自己的值，
  所以其它分类的全局位置不动，但不同分类可以持有相同的 sort_order（种子/历史数据），组内稳定靠 id 兜底。

方案对比：
- **A. 维持全局单列（现状）**：零迁移；跨分类的全局顺序仍可用；重排已原子。
  缺点是分类间顺序耦合（插入一件要挑全局值）、组内语义不显式、重复值无 DB 约束。
- **B. 改为分类内 rank + `UNIQUE(category, sort_order)`**：语义清晰、组内插入简单、DB 可校验。
  需要迁移回填（`ROW_NUMBER() OVER (PARTITION BY category ORDER BY sort_order, id)`）；
  交换顺序会瞬时撞唯一约束，需要 `DEFERRABLE INITIALLY DEFERRED` 或两阶段更新；
  所有按 sort_order 全局排序的读取点都要逐一审。
- **C. 折中**：保留全局列做展示顺序，另加组内 rank 列。兼容旧读取，但双写不一致风险最高。

建议：
- **短期维持 A**：现有页面全部按分类分组展示，B 的收益主要是数据完整性与插入便利，尚无用户可见缺口；
  迁移 + 双写风险大于收益。
- **触发再做 B 的条件（满足任一）**：需要分类顺序可配置或跨分类稳定顺序；需要组内插队而不整组重排；
  出现只按 sort_order 排序的消费方；组内重复值导致 UI 不稳定被实测到。
- 若做 B：一次性迁移 + 可延迟唯一约束，重排端点改为整组 rank 1..N，旧单条端点保留一段兼容期。
- 不论 A/B，读取端一律 `ORDER BY sort_order, id`（现状如此），不要只按 sort_order。
