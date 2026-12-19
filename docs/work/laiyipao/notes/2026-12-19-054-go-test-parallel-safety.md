# 全量 go test 并行安全落地（t520）

- 日期：2026-12-19
- 来源：t519 note 053 §2.1 — 全量 `go test ./...` 多包并行共享同一 PG 时出现 `40P01 deadlock` / `closed pool`，隔离运行均通过。captain 拍板按长期最优落地，不留给记忆。
- 环境：Windows 开发机 + 一次性 PG16（postgres:16-alpine，容器 lyp-t517-pg，端口 55436），全量迁移 + `cmd/seed`，用完删除。

## 1. 取证：scratchdb 能力与 go test 命令现状

### 1.1 scratchdb 已具备"每包独立库"能力，但覆盖不全

`internal/testutil/scratchdb/scratchdb.go`：
- `:67-78` `seq atomic.Int64` + `Name(prefix)` = `前缀+PID+计数器`，进程内唯一、跨进程不重；`⚠️ 不要改回 time.Now()`（`:75`，那正是每秒绕回、互删库的成因）。
- `:80-96` `AdminDSN()` 从 `TEST_DATABASE_URL`(优先)/`DATABASE_URL` 推导管理库 `postgres`。
- `:252-302` `Open(prefix)` → `CREATE DATABASE` 唯一名 → 返回指向新库的 DSN + cleanup；cleanup 用**新连接池**（`:276-289`，复用已 close 的池会 `closed pool`，正是 note 053 症状之一）。
- `:220-231` `DSN(t,prefix)` 无权限才 Skip、其余 Fatal（拒绝假绿）。
- `:137-199` `Sweep`/`SweepPrefix` 清残留库。

**已用 scratchdb 独立库的包**（各自 `const scratchPrefix` + `scratchdb.DSN`）：`internal/service`（`:98-103` 整包共用 `shared` 库）、`internal/store`、`internal/seeder`、`cmd/migrate`、`cmd/seed`、`cmd/prune`、`cmd/smoke_restore`、`cmd/playertest`、`httpapi/httperr`、`httpapi/routes_failpath_e2e`。

**仍直连共享库 `TEST_DATABASE_URL` 的包**（e2e 需"已 migrate+seed 的一致库"，故未走 scratchdb）：
- `cmd/api/run_coverage_test.go:32`、`cmd/api/main_test.go:29` ← **note 053 §2.1 两个 40P01 deadlock 测试所在包**
- `internal/httpapi/handlers_error_test.go:37`
- `internal/httpapi/routes_e2e_test.go:81`
- `internal/httpapi/routes_share_e2e_test.go:21`
- `internal/httpapi/routes_e2e_r17_replay_reaction_timeline_test.go:27`（`scratchdb.AdminDSN()`，管理库）
- `internal/service` 若干并发/anchor 测试在共用库建不起来时退化到 `TEST_DATABASE_URL`

### 1.2 go test 命令现状

- `.github/workflows/laiyipao-ci.yml:148`（server job）：`go test ./... -count=1 -timeout 1200s -coverprofile=coverage.out -covermode=atomic` — **无 `-p 1`**；`:150` `TEST_DATABASE_URL=postgres://postgres@127.0.0.1:5432/laiyipao?sslmode=disable`（共享库）。
- `laiyipao/README.md:86`：同命令，无 `-p 1`。
- `docs/work/laiyipao/notes/2026-12-16-001-laiyipao-test-db-runbook.md:46`：`go test ./... -count=1 -timeout 30m`，注释写"各包串行"但命令未强制。

CI 注释 `:77-78` 已意识到"11 个包并行打同一个 PG 会到 340s+"，用 `-timeout 1200s` 防**假性超时**，但没有防 **deadlock**——超时治标，抢锁治本。

## 2. 方案选择：b（固定 `-p 1`），不采用 a（每包独立库默认化）

任务要求"优先 a 若改动可控；否则 b"。判 **a 不可控**：
1. 直连共享库的 5+ 包（尤其 `cmd/api`、`httpapi` 三个 e2e、`service` 并发）依赖**已 migrate+seed 的一致库**。改成每包独立库需每包自行建库+全量迁移+播种（100 关/敌人/技能/签到等），工程量大。
2. `cmd/api` 的 `run()` 进程级测试通过 `DATABASE_URL` 起真实 server、占端口、引导管理员；改独立库要重构 `requireTestDSN` 与 `writeConfigFile` 的 DSN 注入链。
3. 风险：某包独立库没 seed 到位 → e2e 全 Skip → "测试全绿但没跑"（AGENTS.md 第 11 条假绿）——正是 scratchdb.go 开头反复警告的失效形态。

`-p 1` 是**根治**：`go test` 默认包间并行是 deadlock 的唯一触发条件（note 053 已证"隔离运行均通过"），`-p 1` 让包串行，多个包不再同时写共享库。改动 3 处命令 + 1 条守卫测试，最小且可控。

## 3. 改动（4 文件）

| 文件 | 改动 |
|---|---|
| `.github/workflows/laiyipao-ci.yml` | server job 命令加 `-p 1`，注释写明 deadlock 根因（不是放宽断言） |
| `laiyipao/README.md` | 测试命令加 `-p 1` + 引用 note 053 §2.1 的说明段 |
| `docs/work/laiyipao/notes/2026-12-16-001-laiyipao-test-db-runbook.md` | 命令加 `-p 1` + 注释 |
| `laiyipao/server/internal/testutil/scratchdb/scratchdb_test.go` | 新增 `TestFullGoTestCommandIsSerial` 守卫：读 CI yml 与 README，断言全量命令含 `go test ./... -p 1`，防止未来"顺手优化"删掉导致 deadlock 回归 |

## 4. 可证伪验证：守卫测试 RED→GREEN→注入反证

守卫 `TestFullGoTestCommandIsSerial` 覆盖 CI 与 README 两处命令文本。

- **RED**（临时删 CI 命令的 `-p 1`）：
  ```
  --- FAIL: TestFullGoTestCommandIsSerial (0.00s)
      scratchdb_test.go:273: CI server job: D:\WORKSPACE\fakeToys\.github\workflows\laiyipao-ci.yml 的全量测试命令缺少 "go test ./... -p 1" —— 多包并行会重演 40P01 deadlock，见 note 053 §2.1
  RED_EXIT=1
  ```
- **GREEN**（还原 CI 的 `-p 1`）：`--- PASS: TestFullGoTestCommandIsSerial`，`GREEN_EXIT=0`。
- **注入反证**（临时删 README 命令的 `-p 1`，验证守卫不是只盯 CI）：
  ```
  --- FAIL: TestFullGoTestCommandIsSerial (0.00s)
      scratchdb_test.go:273: README test command: D:\WORKSPACE\fakeToys\laiyipao\README.md 的全量测试命令缺少 "go test ./... -p 1"
  COUNTER_EXIT=1
  ```
- **还原逐字一致**：守卫文件 SHA256 `002C365C0AA7F85353B3960EACC3FDCB66D3860DC5E8D02E93EF1F5B605EC087` 注入前后相同；README 还原后 `RESTORE_EXIT=0`。

## 5. 全量 go test ./... -p 1 验证（PG16）

一次性容器 lyp-t517-pg（postgres:16-alpine，端口 55436），全量迁移 + `cmd/seed`。

**诊断过程（修复前，暴露了一个独立缺陷，见 §7）**：
- 第一次全量（未清理维护库）：`FULL1_EXIT=1`，3 个失败 —— `cmd/api` 两个测试因 `postgres` 维护库被前序测试建了 63 张业务表导致"空库引导失败"前提不成立；`service/TestEnergyPacingTableMatchesDatabase` 因关卡1 `EnergyCost=7`（生成器 6）失败。
- 清空维护库（`DROP SCHEMA public CASCADE`）+ 重建 laiyipao 库后串行重跑：`FULL1CLEAN_EXIT=1`，**只剩** `TestEnergyPacingTableMatchesDatabase`（EnergyCost=7 vs 6）。其余全 ok（httpapi 492s、store 123s、domain 8s、seeder 22s、scratchdb 1.3s、tygen 0.04s）。这次环境干净，排除残留污染 → 定位为 §7 的包内测试状态泄漏。

**修复后全量（最终）**：见 §8 门禁表（两次全量 V1/V2，均 `-p 1`）。

## 6. 门禁

见 §8。

## 7. 真实缺陷修复：TestAbandonBattleRefundsTableEnergyCost 污染共享库

**发现**：全量串行稳定复现 `TestEnergyPacingTableMatchesDatabase` 失败（关卡1 `levels.energy_cost=7`，生成器为 6）。隔离单跑 PASS。

**根因**（file:line 证据）：`internal/service/battle_abandon_test.go:104` `TestAbandonBattleRefundsTableEnergyCost` 在 `:109` 用 `ts.AdminUpdateLevel(ctx,1,{"energy_cost":7})` 改整包共用 scratch 库（`fixture_test.go:98-103` 的 `..._shared` 库）的关卡1 energy_cost，注释 `:102` 明写"生成器是6，这里改成7"，**但没有任何 t.Cleanup 还原**。Go 同包测试按源码顺序执行，它排在 `energy_pacing_test.go` 的用例之前，污染了后者读取的表值。与 `-p 1`（包间串行）无关，是包内测试隔离缺陷。note 053 §2.1 曾把此项归为"(a) 环境/并发"，本轮证据修正了归因：是测试未还原状态。

**复现（RED）**：干净库上按源码顺序跑两测试：
```
--- PASS: TestAbandonBattleRefundsTableEnergyCost (0.10s)
    energy_pacing_test.go:278: 关卡 1：levels 表 EnergyCost=7（存在=true），生成器 6
--- FAIL: TestEnergyPacingTableMatchesDatabase (0.01s)
SEQ_EXIT=1
```

**最小修复**：改库前先 `SELECT energy_cost FROM levels WHERE id=1` 读原值，注册 `t.Cleanup` 用 `UPDATE ... energy_cost=$1` 还原（失败路径也还原）。不改任何生产代码、不改战斗数值判定。

**GREEN**（修复后，同样顺序跑）：
```
--- PASS: TestAbandonBattleRefundsTableEnergyCost (0.09s)
--- PASS: TestEnergyPacingTableMatchesDatabase (0.01s)
ok  github.com/laiyipao/server/internal/service 2.808s
SEQ_EXIT=0
```

**注入反证**：临时把 Cleanup 的还原改成空操作（模拟旧码），energy pacing 立刻 FAIL（EnergyCost=7，`COUNTER_EXIT=1`）；还原后文件 SHA256 `7C769D4B01B4375D6A381BFEFE4A53A029CF40C46919776EB59A4511AA6CCFA3` 前后一致（`SHA_MATCH=True`），gofmt 干净。证明 Cleanup 是修复的根因，非碰巧。

## 8. 门禁与最终退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `go test ./... -p 1 -count=1 -timeout 1800s`（PG16，第 1 次，日志 lyp-t520-full-V1.log） | **0** | 全绿；service 917s、httpapi 451s、store 130s、scratchdb 6.7s（含新守卫） |
| `go test ./... -p 1 -count=1 -timeout 1800s`（PG16，第 2 次，日志 lyp-t520-full-V2.log） | **0** | 全绿；service 1020s、httpapi 650s、store 127s、scratchdb 1.6s |
| `go vet ./...` | 0 | 无输出 |
| `go test ./internal/testutil/scratchdb -run TestFullGoTestCommandIsSerial`（GREEN） | 0 | PASS |
| 守卫 RED（临时删 CI 的 -p 1） | 1 | FAIL，见 §4 |
| 守卫注入反证（临时删 README 的 -p 1） | 1 | FAIL，见 §4 |
| 缺陷修复 RED（两测试顺序跑，未还原） | 1 | FAIL，见 §7 |
| 缺陷修复 GREEN（加 Cleanup 后） | 0 | PASS，见 §7 |
| 缺陷修复注入反证（Cleanup 改空操作） | 1 | FAIL，见 §7 |
| `gofmt -l`（改动文件） | 0 | 无输出 |
| `node scripts/check-docs-integrity.mjs` | 0 | 58 solutions/58 module/失效0/.tmp-*0/规模5项 |

两次全量在**同一份代码**上、各自重建干净库 + 全量迁移 + seed 后串行跑，均 0 FAIL —— 证明并发包不再互撞、包内状态泄漏已修。

## 9. 未确证

- 首次全量中 `cmd/api` 两个测试因维护库被建表而失败：清空维护库后不再复现，属前序测试对 `postgres` 库的写污染，与 `-p 1` 方案无关；本轮未深挖（不在 t520 范围），如实记录。

