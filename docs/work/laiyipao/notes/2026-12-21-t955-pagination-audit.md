# laiyipao 分页正确性审计（limit/offset/count 一致性）（t955）

- 日期：2026-12-21
- 范围：`laiyipao/server`（Go），只读审计 + 最小面修复
- 修复文件：`internal/httpapi/handlers_admin.go`、`internal/service/pagination.go`、`internal/service/stats.go`、`internal/service/recompute_gate.go` + 两个测试文件

## 1. 取证：分页点清单

参数来源只有两处：HTTP 层 `queryInt(c,"limit",…)` / `queryOffset(c)`（`internal/httpapi/middleware.go:500`、`:573`），以及服务层的 `clampLimit`（`internal/service/pagination.go:11`）。

| 端点 / 函数 | 位置 | limit 来源与上限 | 负数 / 0 / 超大 | count 与 data 同 WHERE |
|---|---|---|---|---|
| `/admin/battles` → `AdminListBattles` | handler `handlers_admin.go:640`，service `stats.go:1154` | `queryInt` 原始值；service `AdminKeysetLimit`（缺省 50、上限 200） | service 已夹；**handler 的 next_cursor 用原始 limit**（见 §2 第 1 条） | 是（同一 where 拼 count 与 list，`stats.go`） |
| `/admin/recomputes` → `AdminListRecomputes` | handler `handlers_admin.go:728`，service `recompute_gate.go:674` | 原始值；旧逻辑 `>200 → 50` | 负数 offset → 0；limit>200 → **50**（不是上限 200） | 是（同一 `where`，`recompute_gate.go:696-716`） |
| `/admin/levels` → `AdminListLevels` | handler `handlers_admin.go:167-176`，service `adminapi.go:75` | `queryInt` 缺省 0（0=不限制，保持旧行为）；**无上限** | 负数 = 不限制；offset 仅在 limit>0 时生效 | 是（同一 `whereClause`，`adminapi.go:125-129`） |
| `/admin/users` → `AdminListUsersPage` | handler `handlers_admin.go:399`，service `stats.go:477` | `AdminKeysetLimit` | offset<0 → 0；HasMore 由多取一行决定（`stats.go:482-483`） | 是 |
| `/admin/defenses` / `/challenges` / `/orders` / `/redeem-usages` | `adminapi.go:661/803/962/1111` | `clampLimit(…,50,200)` | 已夹取 | 是 |
| `/admin/announcements` / `/redeem-codes` | `adminapi.go:1524/1772` | `clampLimit(…,50,500)` | 已夹取 | 是 |
| `/admin/audit-logs` | `adminapi.go:2401` | `clampLimit(…,100,500)` | 已夹取 | 是 |
| 玩家侧：钱包流水 / 邮件 / 进度 / 战斗历史 | `economy.go:103/373/1354/1511/1559`、`mail.go:126`、`progression.go:1231/1287` | 全部 `clampLimit` 或显式上限 | 已夹取 | 是 |
| 公告 | `announcement.go:71` | `maxAnnouncementLimit` | 已夹取 | 是 |
| 导出（10 处 `LIMIT 100001`） | `adminapi.go:874/1039/2099/2343/2513`、`stats.go:717`、`adminuserdetail.go:483`、`recompute_gate.go:790` | 固定探测值 | `export_limit.go` 统一常量 + 溢出检测，`export_limit_test.go` 打真库验证 | 不适用（全量导出，非分页） |
| 定时/内部固定 LIMIT | `idempotency.go:141`（LIMIT 100 清理）、`progression.go:342/417`、`mail.go`、`u2.rs` 同型 | 固定常量 | 不适用 | 不适用 |

## 2. 判定表

| # | 候选 | 严重度 | 证据 | 判定 | 处理 |
|---|---|---|---|---|---|
| 1 | next_cursor 用**原始** limit 比较，limit 被服务层夹取后恒不相等 → 尾部战报翻不到 | 高（用户可见的数据丢失） | `handlers_admin.go:688` 旧代码 `if len(items) == limit`；服务层 `stats.go:1155` 夹到 [1,200]。请求 limit=0/-1/201/500 时永远拿不到下一页。同类问题在 `/admin/users` 已修（`handlers_admin.go:404-410`，注释即 R131 G1） | **确认 bug** | **已修**：`nextBattlesCursor` + 导出的 `AdminKeysetLimit`，handler 改用它 |
| 2 | `AdminListRecomputes` 对 limit>200 回落到 50，而不是夹到上限 200 | 中（语义不一致，`pagination.go:7-10` 点名禁止的写法） | `recompute_gate.go:675` 旧代码 `if f.Limit <= 0 || f.Limit > 200 { f.Limit = 50 }` | **确认 bug（语义）** | **已修**：`clampLimit(f.Limit, 50, 200)` |
| 3 | `/admin/levels` 的 limit 无上限，且 limit=0 时 offset 被静默忽略 | 低 | `adminapi.go:132-139`；`levels` 只有约 100 行，offset 又已被 `queryOffset` 封顶 25k | 记录，**本轮不修**：无法写出能区分 500 与 999999 的测试（不足 500 关），不做不可验证的行为改动 | 见 §4 |
| 4 | 负 offset / limit=0 进 SQL → 500 或空页 | 高 → 已不成立 | `queryOffset` 保留负数（`middleware.go:571`），由各 service 夹到 0；`AdminListBattles`/`AdminListRecomputes`/其余后台列表都有夹取 | 无遗留 | — |
| 5 | count 与 data 条件不一致（总数对不上） | 高 → 已不成立 | 抽查 levels、recomputes、battles、users：count 与 list 共用同一个 `where` 字符串 | 无遗留 | — |
| 6 | OFFSET 分页中途插入导致重行/漏行 | 中 → 已有守卫 | `offset_pagination_tiebreak_test.go` 静态扫描所有带 OFFSET 的 SQL，要求 ORDER BY 以唯一键收尾；keyset 与 OFFSET 等价性 `admin_keyset_r77_test.go` | 无遗留 | — |
| 7 | JOIN 放大行数导致分页切错粒度 | 高 → 已有守卫 | 验真统计用子查询预聚合（`stats.go:1173-1183`），`admin_users_verify_test.go:205-211` 断言 limit=1 反复取同一用户 | 无遗留 | — |

## 3. 修复

### 3.1 `/admin/battles` 的 next_cursor

- `internal/service/pagination.go`：新增导出 `AdminKeysetLimit(limit) = clampLimit(limit, 50, 200)`，作为带 next_cursor 的后台列表（users/battles）的唯一口径。
- `internal/service/stats.go:477`、`:1154`：两处 `clampLimit(limit,50,200)` 改为 `AdminKeysetLimit(limit)`（单一来源，口径不会漂移）。
- `internal/httpapi/handlers_admin.go`：新增

```go
func nextBattlesCursor(items []service.AdminBattleView, requestedLimit int) int64 {
	if len(items) == 0 || len(items) != service.AdminKeysetLimit(requestedLimit) {
		return 0
	}
	return items[len(items)-1].ID
}
```

handler 里原来的 `if len(items) == limit && len(items) > 0 { … }` 改为 `next := nextBattlesCursor(items, limit)`。

### 3.2 `AdminListRecomputes` 的 limit 语义

- `internal/service/recompute_gate.go:674`：`if f.Limit <= 0 || f.Limit > 200 { f.Limit = 50 }` → `f.Limit = clampLimit(f.Limit, 50, 200)`。

## 4. 未修的已知低危项（留给后续）

- `/admin/levels`：`limit` 无上限；`limit=0` 时 `offset` 被忽略（`adminapi.go:132-139`）。建议后续统一为 `limit = clampLimit(limit, 0, 500)`（保留 0=全量的旧行为）并同时让 offset 独立生效，但需要先有能区分上限的测试数据（>500 关）。

## 5. 测试与注入反证

| 测试 | 文件 | 覆盖 |
|---|---|---|
| `TestNextBattlesCursorUsesEffectiveLimit` | `internal/httpapi/next_battles_cursor_test.go` | 8 个表驱动用例：满页/不满页/空页，limit 50、0、-1、201、500 |
| `TestAdminListRecomputesLargeLimitUsesCap` | `internal/service/recompute_list_limit_test.go` | 带库：60 行台账，limit=500 必须返回 60（改前 50），缺省仍 50 |

注入反证：

| 注入 | 精确红 | 还原 SHA256 |
|---|---|---|
| `handlers_admin.go`：`service.AdminKeysetLimit(requestedLimit)` → `requestedLimit` | 4 个子用例红（limit=0/-1/201/500），例：`nextBattlesCursor(len=50, limit=0) = 0，期望 50` | 注入 `280F2853…0554F1`，还原后 `5E446754B9BDEABF5D411BE51C3EC7E9155775D4E7EBD94D9C174A4034F0754A` 与注入前一致 |
| `recompute_gate.go`：`clampLimit(...)` → 旧的 `if … { f.Limit = 50 }` | `limit=500 应夹到上限 200 并返回全部 60 行，实际 50 行` | 注入 `0BB0E324…D23FBF`，还原后 `8EC0D829028F6FD87E70542FE6821FA6B499BCFCB20DC810AA81D8DAEA623B56` 与注入前一致 |

## 6. 门禁

| 命令 | 结果 |
|---|---|
| `gofmt -l`（改动文件） | 无输出（干净） |
| `go vet ./...` | 退出码 0 |
| `go test ./... -p 1 -timeout 30m`（TEST_DATABASE_URL 指向本机 PG） | 退出码 0：`internal/httpapi` 435.5s、`internal/service` 811.8s、`internal/domain` 8.4s，其余 ok/cached |
| admin `vitest` / `type-check` | 不适用：本轮未改 admin 前端 |
| `node scripts/check-docs-integrity.mjs` | 退出码 0：失效 0，tracked 7721 |
