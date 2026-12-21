# t68：laiyipao server 原子商城批量重排 + 货币白名单注释对齐

- 任务：t68（laiyipao-dev），复核：t69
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

无 PG 时应 Skip（`openScratchService` / `e2eScratchDB` 的既有语义），不会假装通过。

## 5. 遗留风险

- `sort_order` 仍是全局单列（没有商城/分类维度）：本次只保证同一组内原子交换，
  跨分类的全局显示顺序靠客户端分组，未改数据模型。
- 响应里 `ids`/`sort_orders` 长度一致但未做分页；500 上限是防止一次锁住整表。
- 审计 `target` 用分类名而不是 id 列表：详细映射在 detail 的 before/after 里。
- admin 端尚未接入新端点（不在本任务范围，契约已在上方）。
- `TestEveryRouteHasClientCaller` 要求每条路由都有客户端调用方：admin 未接入前，新端点在
  `laiyipao/server/internal/httpapi/route_consumption_test.go` 的 `KNOWN_UNSERVED` 里有一条带理由的豁免，
  **admin 接上后必须删除该豁免**（`TestEveryExemptionIsJustified` 会检查理由长度与路由存在）。
