# 089 · recompute 引擎版本常量对账（t667）

- 日期：2026-12-20
- 任务：t667（attempt 2，attempt 1 被 stale 重派）
- 范围：`laiyipao/server/`（只读取证 + 注入反证，无产品代码改动）、本 note
- 来源：PRD 侦察 `docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md` 判 R5「版本化」未做。

## 1. 结论先行

**R5 已闭环，无需改代码。** 任务背景（「:50 仍是 `whole-battle/v2`」）在到达本轮时已过时：常量早在 `82a9a8486`（R660）升到 `whole-battle/v3`，且 t571（同日）已在审计段 `:116-137` 做过 v2 之后全部行为变化的逐条判定，结论「无待升版本的语义变化」。本轮独立复核该判定仍成立，并再次证明版本守卫可证伪（还原 v2 → 红，还原字节一致）。按任务步骤 2「不要为改而改」，未新增/修改任何产品与测试代码。

## 2. 取证：常量与消费方

| 项 | 位置 | 事实 |
|---|---|---|
| 版本常量 | `internal/service/recompute_engine.go:54` | `const RecomputeEngineVersionWholeBattle = "whole-battle/v3"`（**非** v2）；`:47-49` 记 v1→v2（t41 反应溅射改纯函数直落 25%），`:50-53` 记 v2→v3（R660 关卡来源改 levels 表权威） |
| 落盘消费 | `recompute_engine.go:160` | `RecordRecompute` 把该常量写入台账 `EngineVersion`，用于区分「哪个引擎判的不符」 |
| 测试消费 | `recompute_engine_test.go:254` | 台账用例断言 `engineVersion != RecomputeEngineVersionWholeBattle`（同源，属同义反复，见 §4） |
| 缓存键消费 | 全仓 grep `cache`/`缓存` | **无**任何 recompute 结果缓存键用到此常量——版本只用于台账标记 + 熔断过滤维度（`recompute_gate.go:620-632` `engine_version<>'skills-only/v1'`）。任务背景提的「缓存键/失效」在本仓不存在，故无「旧缓存错误复用」风险；note 060 已纠正过「按版本键缓存旧快照」的不成立前提，整局重算每次实时跑无缓存 |
| 独立版本常量 | `recompute_gate.go:146/:149` | skills-only/v1、none 两个独立常量，语义不同，不在本任务范围，未动 |

## 3. 取证：v2 之后的行为变化逐条判定

`git log -S 'whole-battle/v3'` → `82a9a8486`（R660）引入 v3。该 commit 之后涉及重算核心（`replay.go`/`engine_combat.go`/`battle.go`/`recompute_engine.go`）的变更，t571 审计段 `:122-131` 已逐条判定，本轮复核无新增：

| commit | 变更 | 升版本判据（是否改变合法 replay_hash 的双端口径） |
|---|---|---|
| `91a6d36c1` | 削甲护甲夹取到 [0, 护甲] | 否——与客户端口径对齐的修复，非口径演进 |
| `866783409` | seed 以 levels 表为权威（t475） | 否——R660 已覆盖该口径变化并记 v3；此为同口径收口 |
| `9a1dbbfdc` | 最短时长检查与通关判据统一 | 否——堵漏怪秒通关的校验修复，双端判定一致 |
| `db8b835b2` / `4c3d523ad` | CodeQL / 性能（单次构筑加载） | 否——不改重算语义，纯静态/性能 |
| `73d8c1065` | 玩家写资产端点幂等键（t657，本轮前序任务） | 否——幂等层，与重算输入无关 |

判定依据先例：t571 审计段 `:131` 记 `12f4a9845`「复活局同口径修复」亦未升版本，形成惯例——**只有改变双端合法 replay_hash 口径的演进才升版本，对齐/修复/性能不升**。

t571 判定 commit `bf91ecaa1` 之后至今，涉及重算核心的 commit 仅 `73d8c1065`（t657 幂等键），与上表一致，无遗漏。

## 4. 守卫可证伪性（注入反证）

`recompute_engine_version_test.go:19-25` `TestRecomputeEngineVersionIsV3` 故意用**字面量** `const want = "whole-battle/v3"` 做期望（非同义反复）——这正是任务步骤 2「写测试钉住版本常量与行为摘要一致」的落点，已在 `bf91ecaa1` 落地。

本轮注入：临时把 `recompute_engine.go:54` 常量改回 `whole-battle/v2` → 守卫 FAIL：

```
--- FAIL: TestRecomputeEngineVersionIsV3 (0.00s)
    recompute_engine_version_test.go:22: RecomputeEngineVersionWholeBattle = "whole-battle/v2"，
    期望字面量 "whole-battle/v3"：R5/R660 后关卡走 levels 表权威，整局重算输入已变，版本不得回退到 v2
FAIL    github.com/laiyipao/server/internal/service
INJECT_V2_TEST_EXIT=1
```

`finally` 还原后 `recompute_engine.go` SHA256 `AE4760A61564078C9544A9FC188CB9DF3EA1F04986A55DA590B41F8ACCE505F7` 注入前后完全一致（`SHA_MATCH=True`），`git status --porcelain -- laiyipao/server` 为空。→ 守卫确实能抓版本回退/凑数升 v4，还原字节级一致。（t571 note 068 曾做 v4 方向注入，本轮补 v2 方向。）

## 5. 全量验证

命令：`TEST_DATABASE_URL=... go test -p 1 -count=1 -timeout 1800s ./...`（一次性 PG16 容器 `t667pg`，端口 55531）。

**库配置教训（本轮踩坑，如实记录）**：首次起库把 `DATABASE_URL` 指向维护库 `/postgres` 并在其上 migrate+seed，导致 `TestRunReportsBootstrapAdminFailure` FAIL——该用例（`cmd/api/run_coverage_test.go:209`）故意把 DSN Path 改为 `/postgres` 并期望「空库引导管理员失败」，前提正是 `/postgres` 无表（见 t549 note 061 §2）。库中有了表后 bootstrap 成功、进而撞上 `occupiedAddr` 预占端口，报「监听…bind: Only one usage…」而非「引导管理员」。**正确配置**：`CREATE DATABASE laiyipao`，migrate/seed 指向 `laiyipao`，`/postgres` 保持空。重建后 `go test ./cmd/api/` 由 FAIL 转 `ok 0.244s`，证实是环境配置问题，非产品缺陷、非 flaky。

- 第一次全量（错误库配置）：`internal/service` 832.913s FAIL（输出截断）＋ `cmd/api` 端口冲突 FAIL；其余包 ok。
- 定位复跑：`go test -p 1 -count=1 ./internal/service/` → **`ok 820.869s`，0 FAIL**；`go test ./cmd/api/` 在正确库配置下 → **`ok 0.244s`**。两个 FAIL 均定位并消除，非产品缺陷（本任务零代码改动）。
- 最终全量（正确库配置）：**`ALLFINAL_EXIT=0`，全部包全绿**，0 FAIL。逐包耗时：`cmd/api 0.225s`、`internal/domain 10.389s`、`internal/httpapi 414.635s`、`internal/service 886.644s`、`internal/store 124.360s`、`internal/tygen 0.049s` 等；service 段 ~887s 再次印证是「慢测试需显式 `-timeout 1800s`」，非死锁/缺陷。注入反证后的版本守卫 `TestRecomputeEngineVersionIsV3` 在该全量中也 PASS。

## 6. 门禁

| 检查 | 结果 |
|---|---|
| `go build ./...` | exit 0 |
| `go vet ./...` | exit 0 |
| `gofmt -l internal/service internal/httpapi` | 无输出（clean） |
| `node scripts/check-docs-integrity.mjs` | 58 份 solutions、失效 0，exit 0 |
| 注入反证后 `git status --porcelain -- laiyipao/server docs/work/laiyipao/notes` | 仅本 note 未跟踪，产品代码零改动 |

（本单无产品代码改动，build/vet/gofmt 仅确认工作区无格式漂移、可编译。）

## 7. 清理

- 一次性 PG 容器 `t667pg` 用完已删除。
- 注入的常量改动已 `finally` 还原，SHA 一致（`AE4760A6...`）。
- 临时日志 `.tmp-t667-*.log` 已删，不入库。
- 未 git add/commit/push，未碰 .local_keys，未动其它子项目。工作树仅本 note 未跟踪；产品与测试代码零改动。

## 8. 遗留 / 后续单

- R5 已闭环：常量停在 v3、守卫可证伪、changelog（`:47-53`）与常量同源。若将来关卡/结算口径再次演进，须同步升版本常量、改 changelog 注释、改守卫字面量三处，并跑注入反证。
- 全量 service 段偶发 flaky（~820s 慢测试）已在 note 054/061 多次记录；CI 需 `-p 1 -timeout 1800s`，遇偶发 FAIL 先单独复跑确认，不怀疑产品代码。
