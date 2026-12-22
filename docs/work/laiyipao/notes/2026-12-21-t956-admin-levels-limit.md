# /admin/levels：limit 无上限 + limit=0 时 offset 被忽略（t956）

- 日期：2026-12-21
- 来源：t955 分页审计记录的低危遗留项
- 范围：`laiyipao/server`（handler + service + 测试）、`laiyipao/admin`（`fetchLevels` 与其单测）

## 1. 取证

| 层 | 位置 | 改前行为 |
|---|---|---|
| handler | `internal/httpapi/handlers_admin.go:158-176` | `queryInt(c,"limit",0)`：limit 缺省 **0**（注释写着「0 表示不限制，保持旧行为：一次拉全部 100 关」）；`queryOffset(c)` 给出 offset（负数被保留，上限 25,000） |
| service | `internal/service/adminapi.go:75` `AdminListLevels` | `if limit > 0 { LIMIT ...; if offset > 0 { OFFSET ... } }` —— limit<=0 时 **LIMIT/OFFSET 都不拼**，offset 被静默忽略；limit 无上限，负数也被当成「不限制」 |
| 统一口径 | `internal/service/pagination.go:11` `clampLimit`、`:31` `AdminKeysetLimit` | 其它后台列表：缺省 50、上限 200（keyset 端点）或 500；`clampLimit` 的注释明确禁止 `> max → 回落 default` 的写法 |
| 前端 | `laiyipao/admin/src/api/index.ts:279` `fetchLevels` | 只传 chapter/keyword，不带 limit → 依赖服务端「0 = 全量」；`LevelsView.vue:142-147` 还从返回的 items 推导章节下拉，若只回 50 行会**丢章节** |

## 2. 语义决定

统一走 `clampLimit(limit, 50, 200)`：

- `limit=0` / 负数 / 未传 → **50**（与其它后台端点一致，而不是 400）；
- `limit>200` → **200**；
- `offset` 负数归零，且**始终生效**（limit 恒 >= 1，OFFSET 总是合法 SQL）；
- 前端 `fetchLevels` 显式传 `limit=200`：关卡总数约 100，这样表格与章节下拉仍拿到全量；超过 200 关时必须改真分页器（已在代码注释里写明）。

选「offset 也归零」而不是「400」：`queryOffset` 对负数一直保留、由各 service 夹取，这是全仓既有约定；为单个端点引入 400 会让同一类参数在不同端点行为不一。

## 3. 改动

- `internal/service/adminapi.go`：加 `limit = clampLimit(limit, 50, 200)`、`offset<0 → 0`；LIMIT 恒拼、OFFSET 独立判断。
- `internal/httpapi/handlers_admin.go`：注释更新，`queryInt` 缺省值改 50（与 service 口径一致）。
- `internal/service/admin_levels_limit_test.go`（新增）：scratch 库补 250 关（id 1001..1250，总数 >200），断言
  1. `limit=500` → 200 行且 total 仍是真实总数；
  2. `limit=0/-1` → 50 行；
  3. `limit=0&offset=50` 的首行 == `limit=200` 基准页第 51 行（offset 生效）。
- 既有测试更新（`limit=0` 不再表示全量，要全量须显式 200）：
  `admin_levels_pagination_test.go`、`level_list_filter_test.go`（5 处）、`admin_levels_stats_test.go`、`admin_service_test.go`。
- `laiyipao/admin/src/api/index.ts` + `laiyipao/admin/tests/api-index.test.ts`（3 条 URL 断言同步）。

## 3.5 顺带修复：一个与本单无关的 flaky（全量门禁首次跑红）

首次全量 `go test ./...` 在 `TestAdminListOrdersLimitCap` 红了：

```
admin_orders_test.go:90: 插入订单失败：ERROR: duplicate key value violates unique constraint "orders_order_no_key" (SQLSTATE 23505)
```

`seedOrderFor` 用 `ADM_ORD_<UnixNano>` 造订单号，而该用例在毫秒内连续插 60 行；
Windows 时钟粒度较粗时两次 `UnixNano()` 相同 → 撞唯一键。这不是本单引入的，
但它会让门禁随机变红。修复：加进程内 `atomic.Int64` 序号后缀
（`ADM_ORD_<UnixNano>_<seq>`），`go test ./internal/service -run TestAdminListOrders -count=5` 连跑 5 次全绿（45.9s）。

## 4. 注入反证

把 `limit = clampLimit(limit, 50, 200)` 改回旧行为 `if limit <= 0 { limit = 0 }`：

- 测试红：`admin_levels_limit_test.go:43: limit=500 应回上限 200 行，实际 350（改前会回全部 350 行）`
- 注入后 SHA256 `FBA06F490260894CFDEBC59FB6CAC1836249D494D8C4E587F8EA67B030A4146E`
- 还原后 SHA256 `641386660918CCDBD478D9A302482EFBB3F55A7DAD8F870CA85D85F55193DB75`，与注入前一致。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `gofmt -l`（改动文件） | 无输出（干净） |
| `go vet ./...` | 退出码 0 |
| `go test ./... -p 1 -timeout 30m` | 退出码 0：`internal/httpapi` 434.5s、`internal/service` 805.2s、`internal/domain` 7.9s，其余 ok/cached（首次跑红见 §3.5，修 flaky 后重跑全绿） |
| admin `pnpm vitest run tests/api-index.test.ts tests/LevelsView.test.ts` | 2 个文件、84 tests passed，退出码 0 |
| admin `pnpm type-check`（`vue-tsc --noEmit`） | 退出码 0 |
| `node scripts/check-docs-integrity.mjs` | 退出码 0：失效 0，tracked 7724 |
