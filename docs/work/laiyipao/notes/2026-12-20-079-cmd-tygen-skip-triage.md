# 2026-12-20 cmd/api bootstrap 与 tygen 的 skip 分诊（t619）

> 任务：t619（attempt 2）｜范围：`laiyipao/server/cmd/**`、`laiyipao/server/internal/tygen/**`、本 note。
> 背景：t549 遗留的 `go test ./...` 非 0 项里，`cmd/api`（bootstrap）与 `tygen` 两处此前只逐名列出、未 bisect；t604 已收尾 service/domain 层的 skip 分诊，本单收尾 cmd 与 tygen。

## 结论（先说结果）

枚举 `laiyipao/server/cmd/**` 全部 **15 处** `t.Skip/t.Skipf`、`internal/tygen` **0 处**，逐条取证后：

- **8 处「过时防御」**：前置已由 `scratchdb.DSN`（或 `scratchDSN`）建好一次性库，后续二次连接 `pgxpool.New`/`store.Open` 失败是**真故障**而非「本机没条件」；原 `Skipf` 会静默吞掉。→ 全部改为 `t.Fatalf`（fail-loud）。
- **5 处「环境守卫」**：连的是基础测试库 `TEST_DATABASE_URL`，**没有**「库已建好」前提，无库 = 本机没条件跑 DB 用例（CI 无 PG 跳过是 README 明文要求）。→ 保留 `Skipf`，补 `[SKIP 分类：环境守卫]` 注释。
- **2 处「真不支持」**：子进程 `main()` 入口（带 `os.Exit`，只能子进程跑）、Windows 专属 flock 分支（当前平台无此行为）。→ 保留 `Skip/Skipf`，补 `[SKIP 分类：真不支持]` 注释。
- **tygen**：`internal/tygen/tygen_test.go` 三个守卫（生成物新鲜度、注册表覆盖、类型映射）全是纯文件/注册表断言，**0 处 skip**；`cmd/tygen` 无测试文件。无需改动。

改后带 seed 的一次性 PG 全量重跑 `./cmd/... ./internal/tygen/...`：**TEST_EXIT=0、FAIL=0、SKIP 仅 1 条**（`TestSeedMainHelper` 子进程入口，与基线一致，无误伤）。门禁 build/vet/gofmt/docs-integrity 全 0。

## 判据（怎么区分四类）

| 类别 | 判据 | 处理 |
|---|---|---|
| 环境守卫 | 连的是**基础** `TEST_DATABASE_URL`，无「前置已建库」保证；无库=本机/CI 没条件 | 保留 Skipf + 注释 |
| 过时防御 | 前置 `scratchdb.DSN` 已建好一次性库；其后的二次连接失败只能是真故障（库被并发删、DSN 拼错） | 改 Fatalf |
| 造不出样本 | 本单 cmd/tygen 未出现 | — |
| 真不支持 | 平台/进程模型决定当前上下文跑不了，且等价不变量有别的测试覆盖 | 保留 Skip + 注释 |

关键依据：`scratchdb.DSN`（`internal/testutil/scratchdb/scratchdb.go:220-231`）的失败语义已显式区分——「管理库不可达 / 无 CREATEDB 权限 → t.Skip；其它任何失败 → t.Fatal（静默跳过等于假装测过了）」。因此 `scratchDSN(t)` 返回后仍 `Skipf("scratch 库连不上")` 是**与底层语义矛盾的过时防御**：能走到那里说明库已建好，连不上只能是故障。

## 逐条归类（15 处）

### 过时防御 → 改 Fatalf（8 处）

| 文件:行 | 原语句 | 前置 | 改后 |
|---|---|---|---|
| `cmd/migrate/main_test.go:93` | Skipf「scratch 库连不上」 | `scratchDSN(t)` 已建库 | Fatalf |
| `cmd/migrate/main_test.go:97` | Skipf「预建冲突表失败」 | 同上 | Fatalf |
| `cmd/migrate/main_test.go:120` | Skipf「scratch 库连不上」 | `scratchDSN(t)` 已建库 | Fatalf |
| `cmd/migrate/main_test.go:125` | Skipf「删表失败」 | 同上 | Fatalf |
| `cmd/seed/main_test.go:94` | Skipf「scratch 库连不上」 | `scratchDSN(t)` 已建库 | Fatalf |
| `cmd/seed/main_test.go:98` | Skipf「预建冲突表失败」 | 同上 | Fatalf |
| `cmd/smoke_restore/main_test.go:44` | Skipf「scratch 库连不上」 | `scratchdb.DSN` 已建库 | Fatalf |
| `cmd/prune/archive_test.go:56` | Skipf「scratch 库连不上」 | `scratchdb.DSN` 已建库 | Fatalf |

`CREATE TABLE users` / `DROP TABLE redeem_codes CASCADE` 失败同理：一次性 scratch 库里这两条 DDL 不该失败，失败即故障，不应静默跳过。

### 环境守卫 → 保留 + 注释（5 处）

| 文件:行 | Skipf 理由 | 为何保留 |
|---|---|---|
| `cmd/api/main_test.go:39` | 无可用测试数据库 | `testService` 连基础 `TEST_DATABASE_URL`，无已建库前提 |
| `cmd/api/run_coverage_test.go:40` | 无可用测试数据库 | `requireTestDSN` 连基础库 |
| `cmd/api/run_coverage_test.go:44` | 测试数据库不可达 | 同上 Ping 失败 |
| `cmd/seed/main_coverage_test.go:62` | 无可用测试数据库 | `baseTestDSN` 连基础库 |
| `cmd/seed/main_coverage_test.go:66` | 测试数据库不可达 | 同上 Ping 失败 |

带 seed 库实测这 5 处全部不触发（`TestBuildAppRoutesAreUp`、`TestReloadConfigAppliesOverlayAndSnapshot`、`TestRunReportsBootstrapAdminFailure`、`TestRunWiresStartupThenFailsOnBusyPort`、`TestSeedMainSubprocess` 全 PASS）。

### 真不支持 → 保留 + 注释（2 处）

| 文件:行 | Skip 理由 | 为何保留 |
|---|---|---|
| `cmd/seed/main_coverage_test.go:30` | 仅作为子进程入口 | `main()` 带 `os.Exit`，父进程直接跑必然跳过；由 `TestSeedMainSubprocess` 以 `T285_SEED_MAIN=1` 拉起 |
| `cmd/api/run_coverage_test.go:175` | Windows 专属分支 | Windows 无 flock 需 fail loud；当前 Linux 平台无此行为，等价不变量由 `single_instance_test.go(!windows)` 覆盖 |

> 本次在 Windows 上跑，`TestRunRejectsInstanceLockOnWindows` 的 `runtime.GOOS != "windows"` 为假，**没有**跳过（实测 PASS），SKIP 集合里没有它。

## 基线对照（带 seed 的一次性 PG）

- 环境：`postgres:16-alpine` 容器 t619pg，回环 55493；`go run ./cmd/migrate` + `go run ./cmd/seed` 完成（迁移到顶，种子 关卡100/波次800/技能42/敌人22/任务12/商城15）。
- 基线（改动前）`go test ./cmd/... ./internal/tygen/... -p 1 -count=1 -v -timeout 900s`：**TEST_EXIT=0**，唯一 SKIP = `TestSeedMainHelper`。
- 改后同命令重跑：**TEST_EXIT=0**，FAIL=0，唯一 SKIP = `TestSeedMainHelper`（`--- SKIP` 逐行核对，与基线逐字一致）。
- 连不上的 `scratch 库连不上` 8 处在此环境下本就不触发——这正是「过时防御」的证据：它们在有库时是死分支，在无库时又会被 `scratchdb.DSN` 先 Skip/Fatal 拦下，永远轮不到自己说话。

## 注入反证（证明改动可证伪）

- 目标：`cmd/prune/archive_test.go` 的 `openPruneScratchDB` 刚改为 Fatalf 的「scratch 库连不上」分支。
- 注入：临时把 `cfg.DatabaseURL = dsn` 改成 `cfg.DatabaseURL = dsn + "_inject_missing"`（保留 dsn 引用以免编译失败，指向不存在的库 → `sslmode` 解析连带失败 → `store.Open` 报错）。
- 第一次注入用 `cfg.DatabaseURL = "::bad dsn::"` 直接替换，导致 `dsn` 变量未使用、**编译失败**（`declared and not used: dsn`），未走到 Fatalf 分支——已还原后重做。教训：注入必须保留被替换变量的引用。
- 结果：`go test ./cmd/prune -run '^TestArchiveWalletFlowsDryRunMovesNothing$' -p 1 -count=1 -v` → `INJECT_TEST_EXIT=1`，`archive_test.go:124: scratch 库连不上（dsn 由 scratchdb.DSN 建好，连不上是真故障）：parse DATABASE_URL: ...sslmode is invalid`，`--- FAIL: TestArchiveWalletFlowsDryRunMovesNothing`。证明该分支**真的会红**（原 Skipf 会静默跳过，正是要消灭的「假绿」）。
- 还原：注入串改回 `cfg.DatabaseURL = dsn`；SHA256 注入前后均 `AF46522D4F5033E25EC55A8D496E82739C26D29EA65C51457114462BBDBA1B9F`，`SHA_MATCH=True`；`git diff` 无 `_inject` 残留。

## 门禁

| 检查 | 结果 |
|---|---|
| `go build ./...` | exit 0 |
| `go vet ./...` | exit 0 |
| `gofmt -l`（7 个改动文件） | 空输出，exit 0 |
| `go test ./cmd/... ./internal/tygen/... -p 1 -count=1 -timeout 900s` | exit 0，FAIL=0，SKIP=1（与基线一致） |
| `node scripts/check-docs-integrity.mjs` | exit 0；58 solutions、失效 0、tracked 7295 |

## 改动清单

- `laiyipao/server/cmd/api/main_test.go`（+3 注释）
- `laiyipao/server/cmd/api/run_coverage_test.go`（+5 注释）
- `laiyipao/server/cmd/migrate/main_test.go`（4 Skipf→Fatalf）
- `laiyipao/server/cmd/seed/main_test.go`（2 Skipf→Fatalf）
- `laiyipao/server/cmd/seed/main_coverage_test.go`（+5 注释）
- `laiyipao/server/cmd/smoke_restore/main_test.go`（1 Skipf→Fatalf）
- `laiyipao/server/cmd/prune/archive_test.go`（1 Skipf→Fatalf）
- 本 note（新增）

合计 8 处过时防御改 Fatalf、7 处保留项加分类注释；`grep -rn "SKIP 分类" laiyipao/server/cmd` 可逐条定位保留项类别与理由。产品代码零改动。

## 边界与后续

- 本单范围是 t549 遗留的 cmd/api bootstrap + tygen 收尾；service/domain 层见 t604 / note 077；其余包（internal/httpapi、seeder、store、testutil/scratchdb 自身）的 skip 不在本单范围。
- 一次性 PG 容器 t619pg 用完已 `docker rm -f`。
- 未 `git add/commit/push`，未碰 `.local_keys` 等真值。工作树里其它子项目改动（miniapp/oa4rust/augmentor）是并行 teammate 的，与本单无关。
