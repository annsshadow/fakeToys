# laiyipao override 输入校验：float 截断与 int4 上限（t932）

- 日期：2026-12-21
- 任务：t932（t927 未修项收口）
- 结论：`toInt64` 对 `float64` 直接 `int64(n)`，`{"base_hp":1.9}` 会**静默截断成 1**；`difficulty` 超过 int4 上限时靠 pgx 编码报错变成 **500**。已在 `AdminUpdateLevel` 白名单校验处集中修复：新增严格解析 `adminIntField`（小数/NaN/Inf/超 int64 一律拒绝）并给 `difficulty` 加 `INTEGER` 上限；测试先红后绿，注入反证精确红、SHA256 还原一致。

## 1. 取证

### 1.1 toInt64 的实现与调用点

`laiyipao/server/internal/service/stats.go:1990-2003`：

```go
func toInt64(v any) (int64, bool) {
	switch n := v.(type) {
	case float64:
		return int64(n), true   // ← 1.9 → 1，-0.5 → 0，无任何提示
	case int, int64, json.Number: ...
	}
}
```

`AdminUpdateLevel` 里的调用点（修前行号）：`stats.go:1557` base_hp、`:1564` wave_count、`:1571` difficulty、`:1578` energy_cost、`:1624` star_targets 元素。`adminapi.go:1374/1381/1451` 也调用 `toInt64`，但**不在本单范围**（只收口 levels override 白名单），未改。

### 1.2 `{"base_hp": 1.9}` 会发生什么

先用新测试在**修前**跑（红）：

```
--- FAIL: TestAdminUpdateLevelRejectsFractionalIntegers/base_hp
    base_hp 传小数应被拒绝（ErrBadInput），实际：<nil>
```

即请求被接受，`base_hp` 落库为 `1`。这比 400 更坏：运营看到 200，却拿到一个自己没输入过的值。

### 1.3 difficulty 超 int4 的下游路径

`migrations/00002_game_config.sql:13`：`difficulty INTEGER NOT NULL`（int4，上限 2147483647）。修前传 `2147483648`：

```
update level: failed to encode args[1]: unable to encode 2147483648 into
binary format for int4 (OID 23): 2147483648 is greater than maximum value for int4
```

pgx 在**编码阶段**就失败，返回的不是 `ErrBadInput`，HTTP 层按默认分支映射成 **500**。输入错误不该以 500 呈现。

## 2. 修复（最小面，集中在 AdminUpdateLevel）

`stats.go`：

- 新增 `adminIntField`（`stats.go:2005-2020`，紧挨 `toInt64`）：`float64` 必须是整数值，且拒绝 NaN / ±Inf / 超出 int64；其余类型仍走 `toInt64`。
- base_hp / wave_count / difficulty / energy_cost / star_targets 元素改用它（`:1558/:1565/:1572/:1585/:1631`）。
- difficulty 增加 int4 上限（`:1578-1581`）：

```go
if v > 1<<31-1 {
    reject(key, "超出 INTEGER 上限（2147483647）")
    continue
}
```

`reject(key, why)` 的输出是 `字段名（原因）`，所以 400 信息天然带字段名；HTTP 层沿用既有 `ErrBadInput → 400` 映射，未改。

不开放任意字段、不动鉴权/事务/审计/缓存失效逻辑。`seed` 分支不变（本来就只收十进制字符串/json.Number，float 已拒绝）；`base_hp` 是 BIGINT，不加 int4 限制；`star_targets` 存 jsonb、读成 `[]int64`，无 int4 问题。

## 3. 测试（先红后绿）

新增 `laiyipao/server/internal/service/admin_level_override_validation_test.go`：

| 测试 | 覆盖 |
|---|---|
| `TestAdminUpdateLevelRejectsFractionalIntegers` | `{base_hp:1.9}` `{wave_count:2.5}` `{difficulty:1.5}` `{energy_cost:2.5}` `{star_targets:[1,1.9]}` 全部 `ErrBadInput` 且错误信息含字段名；全部被拒后 `PlayerLevel` 的 hp/difficulty/energy_cost 与改前一致 |
| `TestAdminUpdateLevelDifficultyInt4Bounds` | `2147483647` 通过并在回执与玩家读路径原样出现；`2147483648` 拒绝且带字段名；拒绝后仍是边界值 |

- **红**（修前）：5 个子用例全部 `实际：<nil>`；int4 用例报上面的 pgx 编码错误。
- **绿**（修后）：两个测试全部 PASS（`ok github.com/laiyipao/server/internal/service 7.997s`）。

## 4. 注入反证

去掉 difficulty 的 int4 上限判断（保留其余代码）：

```
--- FAIL: TestAdminUpdateLevelDifficultyInt4Bounds
    admin_level_override_validation_test.go:86: difficulty=int4 上限+1 应被拒绝（ErrBadInput），实际：
    update level: failed to encode args[1]: unable to encode 2147483648 into binary format for int4 (OID 23)
```

只有这一条断言红，且错误正是修复前要拦截的那条。

- 注入前 `stats.go` SHA256：`987EE7B2A7B6084AD0793062D7411257372C2FF4BF98CDE40FFFEA7CC87083F2`
- 还原后 SHA256：`987EE7B2A7B6084AD0793062D7411257372C2FF4BF98CDE40FFFEA7CC87083F2`（一致）

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `gofmt -l internal/service/stats.go internal/service/admin_level_override_validation_test.go` | 无输出（0） |
| `go vet ./internal/service` | 0 |
| `go test ./... -p 1 -timeout 30m`（`TEST_DATABASE_URL` 指向测试容器） | exit 0：全部包 ok（service 991.7s、httpapi 491.6s、store 127.7s） |
| `npx vitest run tests/LevelsView.test.ts`（admin） | 45 passed |
| `npm run type-check`（admin） | 0 |
| `node scripts/check-docs-integrity.mjs`（仓库根） | EXIT=0（58 份 solutions、失效 0、tracked 7675、.tmp-* 0） |

- 本机全量套件仍需 `-p 1` 串行（并发建临时库会让 service 包超时）。
- 未涉及 miniapp/前端代码改动；admin 定向测试与 type-check 用于确认没被后端改动波及。
- 未碰 `.local.keys`，未做任何 git 操作。

## 6. 遗留

- `adminapi.go:1374/1381/1451` 仍在用截断版 `toInt64`（非 levels override 范围）。若后续要统一语义，应把 `adminIntField` 提升为共享解析器并逐端点补测试。
