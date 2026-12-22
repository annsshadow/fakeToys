# t958 · laiyipao 并发安全审计（go test -race + 共享状态静态审）

日期：2026-12-21　范围：`laiyipao/server`　类型：work

## 结论

- **-race 全量 EXIT=0**：14 个测试包全部 ok，无 DATA RACE、无 panic。
- 静态盘点 16 组包级/共享可变状态与 goroutine 写点：**未发现真并发缺陷**，
  全部判为「只读初始化 / 互斥锁 / 原子量 / 启动期写一次」之一（下表逐条给证据）。
- 新增并发测试 `TestAccessAggConcurrentRecordAndSnapshot`：-race 下先绿，
  去掉 `accessAgg` 的互斥锁后 race detector 精确报 DATA RACE，还原后 SHA 一致再绿。

## -race 全量

命令（工作目录 `laiyipao/server`）：

```
$env:TEST_DATABASE_URL='postgres://postgres@127.0.0.1:55461/laiyipao?sslmode=disable'
go test -race ./... -p 1 -timeout 30m
```

EXIT=0。各包耗时：service 901.7s、httpapi 469.4s、store 124.1s、domain 44.6s、
seeder 19.4s、prune 15.6s、playertest 15.4s、seed 6.8s、migrate 5.2s、
scratchdb 4.0s、smoke_restore 3.5s、auth 2.6s、httperr 2.0s、api 1.8s、
alertcheck 1.1s、vectors 1.1s、config 1.1s、tygen 1.1s；`cmd/loadtest`、
`cmd/tygen`、`internal/apitypes`、`migrations` 无测试文件。
PG 说明：本轮复用本机既有的 lai-t913-pg（127.0.0.1:55461），未新建容器，
因而也没有删除动作（删除别的任务留下的容器会破坏其它在跑的工作）。

## 静态盘点与逐条判定

| # | 共享状态位点 | 并发访问 | 判定 | 证据 |
| --- | --- | --- | --- | --- |
| 1 | `httpapi/middleware.go:294` `accessMetrics = newAccessAgg()` | requestLogger 每请求写（:320）；/metrics 快照读（metrics.go:97） | **安全**：`accessAgg.mu` 锁住 counts/errByUID 的全部读写（:165-191、:204-230）；容量清理只在插入新键时做，已有 `TestAccessErrTopCapKeepsExistingKeys` | 本轮新增并发测试 |
| 2 | `middleware.go:255` `accessLevel atomic.Int32` | 每请求读（:284）；SetLogLevel 写（:280） | **安全**：原子量 | `SetLogLevel`/`logAt` |
| 3 | `middleware.go:31` `devMode bool` | CORS 每请求读（:718）；Register 顶部写（routes.go:36） | **安全**：启动期写一次，之后只读；测试里 `withDevMode` 单线程改 | routes.go:36 |
| 4 | `middleware.go:258` `slowRequestThreshold` | 每请求读（:330） | **安全**：生产只读；唯一写点是测试（access_log_level_test.go:122-124） | grep 全仓 |
| 5 | `middleware.go:1012` `rateLimitScale float64` | `scaleLimit` 构造 limiter 时读（:1026）；SetRateLimitScale 写（:1017） | **安全**：Register 启动期写一次（注释 :1007-1011 明示「之后只读、无需原子」），limiter 内部并发安全 | routes.go、测试串行 |
| 6 | `domain/terrain.go:166` `unknownKindWarned map` | `Terrain.Update` 在结算 goroutine 里并发命中 | **安全**：`unknownKindMu`（R66 已修），已有 `TestWarnUnknownKindConcurrent` | terrain_warn_race_test.go:14-32 |
| 7 | `domain/levelgen.go:827` `levelCache = sync.OnceValue(...)` | 并发首次读 | **安全**：OnceValue 只算一次；返回结构体按值拷贝，内部切片共享只读（全仓无生产写点，仅 settle_coverage_test.go:426 在测试里 append） | grep `levelCache` |
| 8 | `service/equipment.go:111` `equipmentCatalog` IIFE、`service.go:1794` `staticConfig`、`content.go` `enemyByID/skillByID`、`build_parts.go` `allMasteryNodes/masteryNodeFamily`、eigen 缓存 | 并发首次读 | **安全**：均为 OnceValue/包初始化后只读 | 各定义点 |
| 9 | `service/loadout.go:29` `skillRules = domain.DefaultSkillRules()`、`domain/engine_tuning.go:63` `DefaultTuning` | 并发读 | **安全**：纯值 struct，字段为 int/int64；`SkillRules` 结构体本身的切片字段不在此（见 :68-86 定义） | 定义与全部引用 |
| 10 | `domain/content.go`、`gems.go`、`elements.go`、`power.go`、`defense.go` 等 `Seed*`/查找 map | 并发读 | **安全**：包初始化构造，运行期无写 | grep 写点 |
| 11 | `service/service.go:284` `ReloadConfig` | SIGHUP / 测试并发调用；每请求 `Cfg()` 读 | **安全**：`s.cfg` 是 `atomic.Pointer[config.Config]`，整体替换；`Cfg()` 零值时 CAS 兜底（:257-269）；recompute gate 单独同步且已有 `recompute_mode_race_test.go` | service.go:250-296 |
| 12 | `httpapi/httperr/httperr.go:71-74` `logWarn/logError` 函数变量 | Render 每错误读 | **安全**：`SetLoggers` 仅 Register 启动期调一次，之后只读 | grep `SetLoggers` |
| 13 | goroutine 写点：`service/adminuserdetail.go` seg() 9 段（errs[i] 各写各槽）、`httpapi/routes.go` me()、`service/game.go` tailWg、`service.go` LoadWallet、`stats.go` steps | 局部变量/独立槽 | **安全**：无共享写；`for i, step := range steps { go func(i, step){...}(i, step) }` 传参，无循环变量捕获 | 各定义点 |
| 14 | `httpapi/export_gate.go:66-75` | 并发导出 | **安全**：每次 acquire 新建 `time.NewTimer(wait)` 并 `defer timer.Stop()`，无 Timer 重用；`exportsOnce sync.Once` | 定义点 |
| 15 | `store/pool_wrap.go` 包装的 Rows/Row/Tx Close/Release | 并发请求归还连接 | **安全**：Close/Release 置 nil 后幂等；`DB.Close` 仅在进程退出路径（cmd/api defer） | 定义点 |
| 16 | `service/idempotency.go:226` 等待循环 | 每请求 | **安全**：`time.After(10ms)` + `ctx.Done()` 分支，有限 20 次，无 Timer 复用 | 定义点 |

## 新增并发测试与注入反证

`internal/httpapi/access_agg_race_test.go`：
`TestAccessAggConcurrentRecordAndSnapshot` 起 8 个写者（各 200 次
`recordAccess`）+ 4 个读者（各 200 次 `snapshot()`），结束后断言每个身份
5xx 计数恰好 200（并发写不丢计数）。

- 基线（-race）：PASS，`ok github.com/laiyipao/server/internal/httpapi 1.102s`。
- 注入：删掉 `recordAccess` 里的 `a.mu.Lock()` / `defer a.mu.Unlock()`（middleware.go），
  重跑同一用例 → `WARNING: DATA RACE`（多处），精确命中本用例的并发写/快照。
- 还原：middleware.go SHA256 `1DD3252C7FAAF366DC5B06625D9E531DA49B2D7CA34ED0953DCFACCEDDF7F019`
  与注入前一致；重跑 PASS。

## 门禁

- -race 全量：EXIT=0（见上）。
- gofmt：`gofmt -l` 无输出（EXIT=0）。
- go vet：`go vet ./...` EXIT=0。
- docs-integrity：EXIT=0，失效 0（tracked 7727）。
