# t959 · laiyipao SQL 构造安全审计（拼接/动态列名/排序白名单）

日期：2026-12-21　范围：`laiyipao/server`　类型：work

## 结论

- 全仓枚举 SQL 字符串构造：**没有任何用户输入进入 SQL 文本**。所有动态片段
  只有三种来源：常量字面量、白名单 switch/if 的字面量返回值、`$n` 占位符编号；
  用户值一律走查询参数。
- 因此本轮**无生产代码缺陷可修**（判定表下 0 个候选）。补了两条守卫测试钉住
  「唯一进入标识符位置的请求参数」（榜单 kind）的白名单行为，并做了注入反证。

## 取证方法与判定表

枚举口径（grep 全仓 `laiyipao/server`）：

1. `fmt.Sprintf` 且格式串内含 SQL 关键字；
2. `query/sql/where/order/limit +=` 或 `= ... + ...` 形式的拼接；
3. 反引号/引号 SQL 片段与 `+` 的组合、`+table+` 之类动态表名；
4. `IN (` 手工拼接；
5. `strconv.*` 拼进 SQL；
6. 直接进 Query/QueryRow/Exec 的 `fmt.Sprintf`。

判定：拼接来源是用户输入（含缺白名单的排序字段/列名）才是候选。

| # | 位点 | 拼接来源 | 判定 | 依据 |
| --- | --- | --- | --- | --- |
| 1 | `service/adminapi.go:110,125,142,145`（AdminListLevels） | `$%d`，参数是 `len(args)` | 非候选 | chapter/keyword/limit/offset 全走 `args`；keyword 另有转义与长度上限（:112-126） |
| 2 | `adminapi.go:129-130` | `strings.Join(conds)` | 非候选 | conds 只含 #1 的常量片段 |
| 3 | `adminapi.go:462-465`（写波次） | `($1, $%d, $%d)` | 非候选 | 只有占位符与参数 |
| 4 | `adminapi.go:693,987,1036,1803,1809-1811,2099-2101` | `where += " AND ... $n"` | 非候选 | 片段是常量，值在 args |
| 5 | `adminapi.go:1343,1425`（AdminUpdateShopItem） | `fmt.Sprintf("%s = $%d", col, ...)` | 非候选 | `col` 只来自 :1349-1415 的 switch 白名单（name/price/payload/limit_per_day/sort_order/enabled），未知键拒绝 |
| 6 | `adminapi.go:1560,1835,2106,2350,2466,2520` | `where` 变量拼进 SQL | 非候选 | where 由常量片段 + `$n` 组成（#4 同族） |
| 7 | `service/stats.go:1713`（AdminUpdateLevel） | `joinComma(fields)` | 非候选 | 列名来自 switch 白名单（t927 已逐字段取证），值占位 |
| 8 | `stats.go:1842`（AdminUpdateSkill） | 同上 | 非候选 | 同上 |
| 9 | `stats.go:543,696,1235-1255,1392-1403` | `where += 常量` | 非候选 | 全部带 `$n` 占位 |
| 10 | `service/economy.go:137-142`（榜单） | `leaderboardScoreColumn/OrderSQL` | 非候选（白名单） | switch 只返回字面量列/方向；kind 由路由白名单先校验。见下「守卫」 |
| 11 | `economy.go:222,1375,1616` | `participation` 常量 / `$%d` / 常量 | 非候选 | :1375 是 `len(args)+1` 的占位符编号 |
| 12 | `service/verification.go:196` | `sql += 常量` | 非候选 | `br.user_id = $2` |
| 13 | `service/battle_efficiency.go:157-160` | `sql += 常量` | 非候选 | 常量 + `$3` |
| 14 | `service/recompute_gate.go:687,698,708-718,771,782,792` | `fmt.Sprintf(clause, len(args))` + `"$"+strconv.Itoa` | 非候选 | clause 是常量 `$%d` 模板；值在 args |
| 15 | `service/reconcile.go:144` | `q + fmt.Sprintf(" LIMIT %d", reconcileSampleLimit)` | 非候选 | 编译期常量 |
| 16 | `service/season.go:87,140` | `seasonColumns` 常量 | 非候选 | 常量列清单 |
| 17 | `service/progression.go:680-682`（requireAllOwned） | `%s` 拼表名/列名 | 非候选 | table/column 全部来自本包 3 个调用点的编译期常量（:636/:640/:644），值走 `ANY($2)`；函数注释 :664-667 已声明约束 |
| 18 | `service/advice_action.go:74-78`（adviceJSONCount） | `%s` 拼 JSONB 列名 | 非候选 | column 在两个调用点恒为 `"elements_used"`/`"reactions_used"`（:155/:161）；用户给的 element/reaction 是 `key = $2` 参数 |
| 19 | `service/admin.go:356-360`（auditRowSnapshot） | `%s` 拼表名 | 非候选 | 5 个调用点全传字面量（defenses/shop_items/announcements/levels/skills）；`keys` 只在 Go 侧过滤返回的 JSON，不进 SQL |
| 20 | `service/adminuserdetail.go:395` | `strconv.FormatInt(userID, 10)` | 非候选 | 作为 `target = $1` 的参数传入 |
| 21 | `service/service.go:1478` | `loadWalletSQL + " FOR UPDATE"` | 非候选 | 常量 + 占位 |
| 22 | `cmd/prune/main.go:441,471` | `+table+` | 非候选 | table 来自 :90/:114 的白名单常量切片 |
| 23 | `cmd/smoke_restore/main.go:317,325` | `quoteIdent(col/tbl)`、`seq` | 非候选 | 标识符来自 pg_catalog，且 quote_ident/quoteIdent 处理；运维工具 |
| 24 | `store/pool_wrap.go:211`（CopyFrom） | `pgx.Identifier` | 非候选 | pgx 负责标识符引用 |
| 25 | `testutil/scratchdb/scratchdb.go:77,129` | 测试库名 | 非候选 | 测试基础设施，名字由 pid/序号生成并经 quoteIdent(:206) |

补充：`IN (` 全部是常量列表或 `$n`；`= ANY($n)` 是批量查询的标准写法；
未发现从请求参数取列名/表名/排序方向的位点（httpapi 无 sort/order 参数）。

## 守卫与注入反证

本轮没有候选缺陷，因此「修最小面」落在钉住现状的守卫上：

1. `internal/service/sql_injection_guard_test.go`：`TestLeaderboardSQLHelpersNeverEchoInput`
   —— 对 6 个 payload（`x'; DROP TABLE users; --`、`level_exp; DELETE FROM users`、
   `UNION SELECT ...`、`power OR 1=1`、`(SELECT pg_sleep(10))`、多行注释）
   断言 `leaderboardScoreColumn/OrderSQL/ScoresSQL` 精确等于 power 白名单字面量。
2. `internal/httpapi/routes_e2e_test.go`（TestE2EMeConfigLeaderboard）：
   `?type=power%27%3B%20DROP%20TABLE%20users%3B--` 必须 400。

注入反证：把 `economy.go` 的 `leaderboardScoreColumn` 默认分支改成
`return kind, ""`（即把输入原样拼进 SQL）→ 守卫测试精确红
（`leaderboardScoreColumn("x'; DROP TABLE users; --") = "x'; DROP TABLE users; --"`）；
还原后 `economy.go` SHA256 `53E985A6107BED294B758BAB020DEDAF91B47C1B4DB9A6FF09BCCF60AEFBDAA6`
与基线一致，重跑绿。

## 门禁

- gofmt（改动文件）：无输出，EXIT=0。
- go vet ./...：EXIT=0。
- 全量 go test ./... -p 1 -timeout 30m：EXIT=0（PG 复用既有 lai-t913-pg @
  127.0.0.1:55461，未新建容器；httpapi 419.658s、service 813.489s、domain 7.984s）。
- docs-integrity：EXIT=0（solutions 58、module 路径 67、失效 0；tracked 7729）。
