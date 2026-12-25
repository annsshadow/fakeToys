# t174 反应数判真、过期凭证退款、零体力无流水退 0

- 元数据补录（t267）：任务 t174 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（文件名） ｜ 父提交 未记录（原台账未声明） ｜ 判定 未记录（原台账未给 PASS/FAIL）

- 任务：t174（work，captain 指派）
- 子项目：laiyipao/server（Go）
- 分支基线：1daa625fb
- 脱敏级别：0 真值（不写数据库地址/账号；本机无 PostgreSQL 实例）

## 1. 缺陷背景（依据）

1. **反应数不判真**：整局重算已算出引擎的 `ReactionsCount`，但 `replayStatsMismatches` 只比
   kills / leaked / hp_left / score / duration。`reactions` 决定战利品（`computeLoot` 的
   `divNonNeg(reactions,10)*ReactionBonus`）与任务进度，只要不超过
   `min(shots*8, maxKills*20)` 的上界，enforce 档也会放行多报的反应数。
2. **过期凭证的资源永久损失**：`AbandonBattle` 对过期凭证直接报错，而库里没有回收任务。
   过期后凭证既不能结算也不能放弃，开战时实扣的体力/复活币永久消失。
3. **零体力多退**：无 `battle_start` 流水（0 体力关卡根本不写流水；老数据也可能没有）
   时，放弃按 `levels` 的**当前**价格退款。运营改过价就会凭空多退。

## 2. 改动清单

源码：

- `server/internal/domain/replay.go`：`ReplayStats` 增 `Reactions`（取引擎 `ReactionsCount`）；
  `ReplayWithExtraBaseHp` 一并填充。
- `server/internal/service/recompute_engine.go`：`replayStatsMismatches` 增
  `reactions` 精确比较（与 kills/leaked/hp_left 同口径，不做容差）。
- `server/internal/service/battleabandon.go`：删除过期拒绝分支（过期凭证也走退款）；
  体力退款只认 `wallet_flows` 实扣，无流水退 0（不再回退 `gl.EnergyCost`）；注释与 SELECT 同步。

测试：

- 新增 `server/internal/service/recompute_reactions_test.go`：enforce 档多报/少报均拒发且台账 1 行；
  shadow/off 档不拒发。
- 新增 `server/internal/domain/settle_expanded_stats_test.go`：reactions 负数/超上界被拒、合法输入放行。
- `server/internal/service/recompute_stats_compare_test.go`：reactions 多报/少报两条用例。
- `server/internal/service/recompute_mode_fixture_test.go`：`fillHonestStats` 填真实 reactions。
- `server/internal/service/recompute_engine_test.go`：TS 夹具用例用 Go 引擎结果补 reactions。
- `server/internal/service/revive_recompute_test.go`：复活局 outcome 带 reactions。
- `server/internal/service/battle_abandon_test.go`：无流水用例改判「退 0 且钱包不变」；
  新增过期凭证「退一次、二次放弃被拒」。

## 3. 验证

| 命令 | 结果 |
|---|---|
| `go vet ./...` | 通过（无输出） |
| `gofmt -l ./internal/domain ./internal/service` | 通过（无输出） |
| `go test ./internal/domain/ -count=1` | **ok** 20.1s |
| `go test ./internal/service/ -run 'TestReplayStatsMismatches\|TestSettleStatsCompare\|TestRecomputeMode\|TestRecomputeGate\|TestStrictness' -count=1` | **ok** |

RED（先写用例、后加比对）：`TestReplayStatsMismatches` 在加 reactions 比较前 FAIL
（`got [] want [reactions]`），加后 ok。

本机无 PostgreSQL（`127.0.0.1:5432` 拒连）：依赖数据库的用例
（`TestSettleStatsCompareReactions`、`TestAbandonExpiredTokenRefundsOnce`、
`TestAbandonFallsBackToLevelPriceWithoutFlow` 等）在本机 SKIP，只验证编译与纯逻辑；
需在有 PG 的环境跑一次确认。

## 3.5 结果（t267 补录）

原台账无独立结果节，按 §3 验证归纳（未新增读数）：`go vet ./...` 与 `gofmt -l` 通过；`go test ./internal/domain/ -count=1` ok 20.1s；服务族定向用例 ok；RED 反证：`TestReplayStatsMismatches` 加 reactions 比较前 FAIL（got [] want [reactions]），加后 ok；DB 用例因本机无 PostgreSQL SKIP，需在有 PG 环境复核（:54-57）。

## 4. 取舍与已知限制

- reactions 用精确相等而不是容差：引擎与客户端应逐次一致，容差会给多报留空间。
- 过期凭证允许放弃是**安全**的：退款后凭证 `used_at` 已置，不能再结算也不能再放弃。
- 结算侧仍拒绝过期凭证（`IsUsable`）：这是有意的，过期只退不回。

## 5. 回滚

三个提交按源码/测试/台账拆分，可单独 revert；迁移无关。
