# adminapi 其余 toInt64 截断位点（t935）

- 日期：2026-12-21
- 任务：t935（t932 遗留收口）
- 结论：`AdminUpdateShopItem` 的 `limit_per_day` / `sort_order` / `price|payload` 仍在用截断版 `toInt64`。现已统一复用 t932 的 `adminIntField`，并给两个 `INTEGER` 列补 int4 上下界；小数/NaN/Inf/超 int64 一律 400 带字段名，不做四舍五入。

## 1. 取证：三处调用

| 位点 | 字段 | 目标列 / 载体 | 下游语义 | 修前 float 输入的实际结果 |
|---|---|---|---|---|
| `adminapi.go:1374` | `limit_per_day` | `shop_items.limit_per_day INTEGER NOT NULL DEFAULT 0`（`migrations/00006_economy.sql:61`） | 每日限购次数，`0` = 不限 | `1.9 → 1`；`-0.5 → 0`（截断后 `v < 0` 不成立，被当成「不限」接受）；`2147483648 → pgx 编码错误 → 500` |
| `adminapi.go:1381` | `sort_order` | `shop_items.sort_order INTEGER NOT NULL DEFAULT 0`（`:62`） | 商城展示排序，可为负 | `2.5 → 2`；`-1.9 → -1`；`2147483648 → 编码错误 → 500` |
| `adminapi.go:1451` | `price` / `payload` 的每个值（`toIntMap`） | `shop_items.price/payload JSONB`，读回 `map[string]int` | 购买扣费 / 发放内容 | `{"coin":1.9} → 1`；`{"coin":-0.5} → 0`（`n < 0` 不成立，负价被接受成 0 价）；超大值 `int64(1e19)` 是实现定义的 |

共同根因：`toInt64` 的 `case float64: return int64(n), true`（`stats.go:1990-2003`）。HTTP body 的 JSON 数字全部以 `float64` 到达，因此每个「整数字段」都能被小数静默改值。`-0.5 → 0` 尤其坏：它绕过 `v < 0` / `n < 0` 检查，落到一个合法值上。

## 2. 修复

`adminapi.go`，复用 `stats.go:2005-2020` 的 `adminIntField`（t932）：

- `limit_per_day`：`adminIntField` + `v > 1<<31-1` 拒绝（`超出 INTEGER 上限（2147483647）`）。
- `sort_order`：`adminIntField` + `v < -(1<<31) || v > 1<<31-1` 拒绝（`超出 INTEGER 范围（-2147483648..2147483647）`）。
- `toIntMap`：内层改用 `adminIntField`（`price`/`payload` 是 jsonb，无 int4 列上限，因此只收紧「必须是整数」）。

错误仍走 `reject(key, why)` → `ErrBadInput` → HTTP 400，信息形如 `limit_per_day（必须是非负整数）`。鉴权、事务、审计、缓存失效均未改；语义仍是拒绝，不是四舍五入。

## 3. 测试（先红后绿）

新增 `laiyipao/server/internal/service/admin_shop_int_truncation_test.go`（用一次性库，不污染共享库）：

| 测试 | 覆盖 |
|---|---|
| `TestAdminUpdateShopItemRejectsFractionalInts` | `{limit_per_day:1.9}` `{sort_order:2.5}` `{price:{coin:1.9}}` `{payload:{coin:1.9}}` 全部 `ErrBadInput` 且信息含字段名；被拒后 `limit_per_day/sort_order` 与改前一致 |
| `TestAdminUpdateShopItemInt4Bounds` | `limit_per_day=2147483647`、`sort_order=-2147483648` 通过并原样落库；`limit_per_day=2147483648`、`sort_order=2147483648`、`sort_order=-2147483649` 全部 400 带字段名 |

- **红**（修前）：4 个子用例 `实际：<nil>`，读回显示 `limit 3→1 sort 1→2`；int4 用例报 `unable to encode 2147483648 into binary format for int4 (OID 23)`。
- **绿**（修后）：两测试全部 PASS（`ok ... 8.264s`）。

## 4. 注入反证

把 `limit_per_day` 一处改回 `toInt64`：

```
--- FAIL: TestAdminUpdateShopItemRejectsFractionalInts
    --- FAIL: .../limit_per_day
        admin_shop_int_truncation_test.go:44: limit_per_day 传小数应被拒绝（ErrBadInput），实际：<nil>
        admin_shop_int_truncation_test.go:60: 被拒绝的写入改动了数据：改前 limit=3 sort=1，改后 limit=1 sort=1
```

其余三个子用例仍 PASS（精确红）。

- 注入前 `adminapi.go` SHA256：`989C6D4A303CF194C49577DBCA8C480FB55B69FB94162EF376F049D79E8B95B1`
- 还原后 SHA256：`989C6D4A303CF194C49577DBCA8C480FB55B69FB94162EF376F049D79E8B95B1`（一致）

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `gofmt -l internal/service/adminapi.go internal/service/admin_shop_int_truncation_test.go` | 无输出（0） |
| `go vet ./internal/service` | 0 |
| `go test ./... -p 1 -timeout 30m`（`TEST_DATABASE_URL` 指向测试容器） | exit 0：全部包 ok（service 942.5s、httpapi 521.2s） |
| `npx vitest run tests/EconomyView.test.ts tests/api-index.test.ts`（admin） | 68 passed |
| `npm run type-check`（admin） | EXIT=0 |
| `node scripts/check-docs-integrity.mjs`（仓库根） | EXIT=0（58 份 solutions、失效 0、tracked 7681、.tmp-* 0） |

- 本机全量套件仍需 `-p 1` 串行。
- 未改前端代码；admin 定向测试选的是覆盖 `patchShop` / `updateShopItem` 的两个文件。
- 未碰 `.local.keys`，未做任何 git 操作。
