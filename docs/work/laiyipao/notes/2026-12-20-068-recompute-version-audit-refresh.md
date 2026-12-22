---
date: 2026-12-20
task: t571
module: laiyipao
tags: [recompute, engine-version, audit-refresh, no-code-change]
---

# t571 — R5 引擎版本化复核与审计结论更新

## 结论（captain 指定路径）

t571 派发时假设 `recompute_engine.go:50` 仍为 `whole-battle/v2`、R5 是「未做的 P1 真缺陷」。只读核对后判定为**已修复 / 审计过时**，并按 captain 补充提示检查了 v3 之后算法是否又发生未版本化变更——结论是**没有应升版本的变更，不升 v4**。遵守「不要为凑一个提交强行升版本」。

本次**未修改任何产品/测试代码**；仅更新审计文档结论并留本 note。

## 1. 当前真实状态（决定性证据）

- `laiyipao/server/internal/service/recompute_engine.go:54`：`const RecomputeEngineVersionWholeBattle = "whole-battle/v3"`（不是 v2）。
- `:47-53` 注释记录 v1→v2（t41 反应溅射改 0.4 权重+暴击→纯 25%）、v2→v3（R660 关卡来源改 levels 表权威）；`:160` 台账写入 `EngineVersion: RecomputeEngineVersionWholeBattle`。
- `laiyipao/server/internal/service/recompute_engine_version_test.go:19` `TestRecomputeEngineVersionIsV3`，`:20 const want = "whole-battle/v3"`——用**字面量**钉死（非拿常量自己比自己的同义反复），注释「R5 收口 2026-12-19」。版本回退或凑提交升 v4 都会使其变红。
- git 时间线：`82a9a8486`（12-15，R660 开战/结算同源切 levels 表权威 + 引擎 v3）→ `bf91ecaa1`（12-19，t480 加版本守卫）→ `d7dcfadd2`（t542 note 060 复核判已闭环）。
- 前序复核：`docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md:110` 已标「已修 `82a9a8486`」；`docs/work/laiyipao/notes/2026-12-20-060-recompute-engine-v3-recon.md` 已纠正「按版本键缓存旧快照」的不成立前提（engine_version 只是台账标签 + 熔断过滤维度，`recompute_gate.go:620-632` 用 `engine_version<>'skills-only/v1'` 过滤；整局重算每次实时跑无缓存）。

## 2. v3 之后算法变更逐条判定（t571 增量价值）

升版本的触发条件是「双端口径演进改变合法 replay_hash 值」（v1→v2、v2→v3 皆属此类）。逐条核对 82a9a8486 之后触及重算/结算的提交：

| 提交 | 变更 | 判定 |
|---|---|---|
| `91a6d36c1`（12-17） | 削甲夹取 `domain/engine_combat.go` effectiveArmor | 服务端向客户端 `engine.ts` 三处 `... : 0n` 对齐的 bug 修复；修复前服务端算错导致整局重算哈希不符、合法战报被拒，客户端口径一直正确，合法 hash 值未变 → 非口径演进 |
| `866783409`（12-19） | seed 表权威下发链路 `game.go` NewLevelResp | 修 `/config`、`/levels/:id`、battle token、replay 四处 seed 不一致（note 043），同为向表权威对齐的下发链路 bug → 非口径演进 |
| `9a1dbbfdc`（12-17） | 通关判据 `domain/battle.go` ValidateSettle（enemiesResolved + 最短时长） | 改的是结算校验，不进重算引擎输入（`domain.ReplayWithExtraBaseHp` 入参 gl/build/seed/cardpicks），不影响 replay_hash |
| `db8b835b2`（12-18） | CodeQL 整数窄化（`domain/levelgen.go` 等） | 边界防护，正常输入下结果不变 |
| `4c3d523ad`（12-19） | 技能升级单次构筑加载 | 读路径性能，AST 守卫，不改 hash 口径 |

先例：`12f4a9845` 复活局 replay_hash 重算同口径修复亦未升版本，处理一致。

**结论**：v3 之后无「双端口径演进改变合法 replay_hash」的变更，**不升 v4**。

## 3. 文档同步判定

- `docs/projects/laiyipao/04-决策记录.md` grep 无 v2/v3 版本推荐；D1 推荐已在 `:44-49` 追加 2026-12-15 推翻说明（改走 (a) 表权威）。无因本次判定而过时的推荐需更正。
- `docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md`：主表 R5（`:32`）、I-11（`:54`）仍写「真缺陷 P1（未做）」是 12-15 历史快照。按「追加不覆盖」在文末追加「2026-12-20 再复核」段，标明已修复、v3 后算法变更逐条判定、不升 v4 理由；原条目保留不动。

## 4. 反证（证明「凑提交升版本」被守卫挡住）

目的：验证「不升版本」判定与守卫互为印证——若有人为凑提交把常量升 v4，守卫必 RED。

- 注入：`recompute_engine.go` `= "whole-battle/v3"` → `= "whole-battle/v4"`。
- 结果：`go test ./internal/service -run '^TestRecomputeEngineVersionIsV3$' -count=1` → FAIL：
  `recompute_engine_version_test.go:22: RecomputeEngineVersionWholeBattle = "whole-battle/v4"，期望字面量 "whole-battle/v3"…`，`INJECT_V4_TEST_EXIT=1`。
- 还原：`try/finally` 原子写回，SHA256 前后一致 `AE4760A61564078C9544A9FC188CB9DF3EA1F04986A55DA590B41F8ACCE505F7`（`SHA_MATCH=True`）。

首次注入脚本因 .NET `[System.IO.File]` 静态方法不认 PowerShell `Set-Location`（用 .NET 当前目录而非 PS location）报路径找不到；因 `finally` 保护未产生脏状态（`SHA_MATCH=True`）。改用绝对路径重做成功。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `go build ./...` | `GO_BUILD_EXIT=0` |
| `go vet ./...` | `GO_VET_EXIT=0` |
| `gofmt -l laiyipao/server/internal/service` | `GOFMT_CLEAN`（无输出；本次无 go 文件改动） |
| `node scripts/check-docs-integrity.mjs` | 58 份 solutions、校验 67 module 路径/51 正文路径/18 互链、失效 0、临时产物 0；`DOCS_INTEGRITY_EXIT=0` |
| 定向带库测试（一次性 PG） | `ok github.com/laiyipao/server/internal/service 4.167s`，`DIRECTED_TEST_EXIT=0` |

## 6. 定向带库测试明细

一次性库：`docker run --name t571pg postgres:16-alpine`（端口 55476，仅本地回环），`CREATE DATABASE laiyipao`，`go run ./cmd/migrate` + `go run ./cmd/seed`（敌人 22/技能 42/关卡 100/波次 800）均 EXIT=0。测试完 `docker rm -f t571pg`。

覆盖 9 条：`TestRecomputeEngineVersionIsV3`、`TestRecordRecomputeWritesRow`、`TestRecordRecomputeNullsRecomputedWhenAbsent`、`TestRecordRecomputeRejectsUnknownModeByDowngrading`、`TestSettleRecomputeDoubleSettleWritesLedgerOnce`、`TestSettleRecomputeMismatchIsRecordedOnce`、`TestRecomputeAcceptsClientSideHash`、`TestRevivedSettleRecomputeMatchesClientHash`、`TestAdminSkillEditDoesNotAffectRecompute`。确认 v3 常量在真实库路径下台账写入/幂等/哈希校验均正确，无回退。

## 脱敏声明

本 note 只含仓库相对路径、行号与 commit hash，不含任何密钥、令牌、口令、真实域名/IP、主机名、SSH 端口、个人姓名/邮箱/手机、本机绝对路径或私人目录。符合 AGENTS.md「Secrets & Environment Data」约束。
