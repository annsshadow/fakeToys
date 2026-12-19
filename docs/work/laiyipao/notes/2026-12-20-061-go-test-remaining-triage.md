# 061 · 全量 go test 剩余失败分诊（t549）

- 日期：2026-12-20
- 任务：t549（attempt 2，attempt 1 被 stale 重派）
- 范围：`laiyipao/server/`（只读取证 + 无产品缺陷故无代码改动）、本 note
- 来源：t519 note 053 / t520 note 054 / t541 note 058 列的四类"剩余失败"：`cmd/api`（bootstrap）、`domain` 文档/时区守卫、`service` energy pacing、`tygen`。

## 1. 结论先行

四类失败**无一是当前工作树的产品缺陷**。它们是 t519（生成物/文档漂移）、t520（包内测试污染共享库 + 并行抢锁）、t541（撞默认 600s timeout）已逐项修复或定性的历史问题。本轮在**一次性 PG16 + 正确口径 `-p 1 -timeout 1800s`** 下逐包隔离复跑，四类全绿；全量见 §5。未改任何产品/测试代码。

## 2. 环境

- 一次性容器 `t549pg`（`postgres:16-alpine`，端口 55472，避开并行任务 t543-pg 的 55470）。
- `CREATE DATABASE laiyipao` + `DATABASE_URL` 指向它，`go run ./cmd/migrate`（42 个迁移）+ `go run ./cmd/seed`（关卡 100 / 技能 42 / 敌人 22 …）完成。
- `TEST_DATABASE_URL` 同值传给 go test。用完删除容器（§7）。

## 3. 逐包隔离分诊（一次性 PG，各包独立跑）

| 包 / 用例 | 命令 | 结果 | 判定 |
|---|---|---|---|
| `internal/domain`（文档/时区守卫全包） | `go test ./internal/domain -p 1 -count=1` | `ok 9.713s` EXIT=0 | 已修（t519）：文档漂移、时区守卫全绿 |
| `internal/tygen`（生成物新鲜度守卫） | `go test ./internal/tygen -p 1 -count=1` | `ok 0.044s` EXIT=0 | 已修（t519）：生成物与注册表一致 |
| `cmd/tygen` | `go test ./cmd/tygen -p 1 -count=1` | `[no test files]` EXIT=0 | 无测试文件，非失败项 |
| `cmd/api`（含 bootstrap 两用例） | `go test ./cmd/api -p 1 -count=1 -v` | `ok 0.265s` EXIT=0，13 用例全 PASS | 已修（t520 -p 1）：`TestRunReportsBootstrapAdminFailure`、`TestRunWiresStartupThenFailsOnBusyPort` 均绿；维护库 `/postgres` 干净时"空库引导失败"前提成立 |
| `internal/service -run TestEnergyPacing` | `go test ./internal/service -run 'TestEnergyPacing' -p 1 -count=1 -v` | `ok 3.123s` EXIT=0，3 用例全 PASS | 已修（t520 §7 Cleanup 还原）：`TestEnergyPacingTableMatchesDatabase` 读生成值 6 与 seed 一致；`TestEnergyPacingCheckerCatchesInjection` 三种注入都能被抓 |

## 4. 注入反证（证明守卫可证伪，非摆设）

任务要求"至少 1 条注入反证并还原 SHA"。因无产品缺陷可修（三类均已在 t519/t520/t541 修复），按 t541 note 058 §5 先例，注入改为**验证检测手段有效性**。

**目标**：`internal/domain/readme_drift_test.go:84` `TestReadmeMigrationCountMatchesEmbed`——按正则 `(\d+)\s*个\s*goose\s*迁移` 比对 README 迁移数与实际嵌入迁移文件数。

**首次尝试（打错文件，记录为教训）**：改仓库根 `README.md` 的"42 个 goose 迁移"→99，测试仍 PASS。原因：`readmeText`（`:50-53`）从包工作目录 `laiyipao/server/internal/domain` 依次找 `../../../README.md`，解析到的是 **`laiyipao/README.md`**，不是仓库根 README。根 README 的迁移数不是这条守卫的判据。SHA 还原一致（`5C9971A1…`）。

**正确注入**：改 `laiyipao/README.md:42` 的"42 个 goose 迁移"→99：

```
readme_drift_test.go:98: README 写「99 个 goose 迁移」，实际嵌入的迁移文件有 42 个
--- FAIL: TestReadmeMigrationCountMatchesEmbed (0.00s)
FAIL    github.com/laiyipao/server/internal/domain  0.034s
INJECT_EXIT=1
```

`finally` 还原后 SHA256 `C467D6BCD7B11D819ACA4C83C508C7131A91AFBED78C9329E4B9656AEEEBEB24` 注入前后完全一致（`SHA_MATCH=True`），`git diff --stat` 对两 README 为空。→ 守卫确实能抓文档漂移；还原字节级一致。

## 5. 全量验证

命令：`TEST_DATABASE_URL=... go test ./... -p 1 -count=1 -timeout 1800s`（后台 job pwsh-a8ea0089e1d24e4c，完整日志在临时目录不入库）。

**结果：`FULL_EXIT=0`，全部包全绿。** 逐包耗时（与 note 054 §8 两次全量同量级）：

```
ok  cmd/alertcheck 0.090s          ok  cmd/api 0.236s
ok  cmd/migrate 5.001s             ok  cmd/playertest 13.884s
ok  cmd/prune 14.782s              ok  cmd/seed 4.519s
ok  cmd/smoke_restore 2.352s       ok  cmd/vectors 0.037s
ok  internal/auth 0.200s           ok  internal/config 0.062s
ok  internal/domain 8.070s         ok  internal/httpapi 485.105s
ok  internal/httpapi/httperr 0.616s ok  internal/seeder 25.503s
ok  internal/service 923.423s      ok  internal/store 125.838s
ok  internal/testutil/scratchdb 1.423s  ok  internal/tygen 0.045s
（cmd/loadtest、cmd/tygen、internal/apitypes、migrations 无测试文件）
```

- 之前 t519 note 053 §2.1 列的四项（`cmd/api` bootstrap 两例、`TestEnergyPacingTableMatchesDatabase`）在 `-p 1` 串行 + 干净库下**全部不复现**。
- service 段 923s 再次印证 note 058 判定：这是"慢测试需显式 `-timeout 1800s`"，非死锁/非缺陷；`go test` 默认 600s 会误杀。
- 这也验证了 t538/t517 后续新增的测试（`upgrade_power_snapshot_test.go`、`share_expiry_test.go`、`routes_r13_growth_snapshot_e2e_test.go` 等）未引入包内共享库污染——全量带库跑全绿。

## 6. 门禁

| 检查 | 结果 |
|---|---|
| `go build ./...` | exit 0 |
| `go vet ./...` | exit 0 |
| `gofmt -l ./internal ./cmd` | 无输出（clean） |
| `node scripts/check-docs-integrity.mjs` | 失效 0，exit 0 |
| 注入反证后 `git diff --stat` 两 README | 空（还原一致） |

（本单无产品代码改动，gofmt/build/vet 仅确认工作区无格式漂移、可编译。）

## 7. 清理

- 一次性 PG 容器 `t549pg` 用完删除（§5 全量结束后执行）。
- 注入的两处 README 改动均已 `finally` 还原，SHA 一致。
- 未 git add/commit/push，未碰 .local_keys，未动其它子项目。

## 8. 遗留 / 后续单

- 四类失败已确认在正确口径下不复现；若 CI 仍出现，优先查是否漏了 `-p 1` 或 `-timeout 1800s`（见 note 054/058），而非怀疑产品代码。
- 文档守卫实际读 `laiyipao/README.md`（非仓库根 README）——维护迁移数时改对文件；仓库根 README 的迁移数由 `docs-integrity` 另行守护，两者都要同步。
