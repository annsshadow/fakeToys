# t269 结算抬分修复：余量内抬分不得提星（F1）+ waves 比对收口（F2）+ 分数规则同源（F3）

- 日期：2026-12-23
- 范围：`laiyipao/server/internal/service/`、`laiyipao/server/internal/domain/replay.go`
- 来源：t173 重审发现项

## 1. 改动

- **F1（中）**：`recomputeEngine` 改为返回 `(*domain.ReplayStats, error)`（只有哈希相符且统计一致时非 nil）。`SettleBattle` 在重算之后、`loot` 序列化之前调用 `clampSettleToVerifiedScore`：
  - 核验分 ≥ 上报分：不动；
  - 核验分 < 上报分：把 `in.Score` 换成核验分，重跑纯函数 `ValidateSettle`，重算星级与掉落，`Clamped=true`，`ClampReason` 写明「得分按整局重算值钳制：X → Y」；
  - 钳制后仍不合法则拒绝结算（fail-closed），不静默保留上报值。
  - `lootRaw` 的序列化从校验之前移到钳制之后，避免把旧星级的掉落写进战报。
- **F2**：`replayStatsMismatches` 注释补上 waves **刻意不比**的理由（展示字段，只落 `wave_reached`，不参与星级/掉落/胜利/任务），新增 `TestReplayStatsMismatchesIgnoresWaves` 钉住这个省略。
- **F3**：`recomputeEngine` 的分数规则由写死的 `domain.DefaultScoreRules()` 改为 `s.gameConfig(ctx).ScoreRules`（与 `/config` 下发同一份）；`replay.go:417` 附近注释改为准确描述；新增源码守卫 `TestRecomputeUsesConfigScoreRules`，防止再次漂移。

## 2. 依据

- F1 根因：`ValidateSettle` 只校验 `score <= scoreCapFor(duration)`（`domain/battle.go:658-668`），星级完全按上报 score 重算（`battle.go:750-759`）；而哈希相符时 score 允许 5%+100 余量（`recompute_engine.go` 的 `replayStatsMismatches`）。第 1 波满分 2311 时余量 215.55，跨 1925 的 1→2 星门槛只需 85 分，因此「余量内抬分」可稳定跨星。
- 复现：level 1、seed 424242，完成 4 波/3 杀/2 漏/1 反应，引擎核验分 9246（1 星）；上报 score=16915（余量内）时 `ValidateSettle` 判 2 星。
- F2：waves 只写进 `battles.wave_reached` 供战报与运营统计，未进入星级/掉落/胜利/任务进度；引擎侧 `e.WaveIndex+1` 与客户端口径本就可能差一波，强行比对只会整局误拒。
- F3：注释声称 rules「从 /config 转来」，代码却传常量；今天两者同值，一旦规则可配置就会误拒合法局。

## 3. 验证方式

在 `laiyipao/server` 下：

```powershell
go test ./internal/service/ -run 'TestClampSettleToVerifiedScore|TestReplayStatsMismatches|TestRecomputeUsesConfigScoreRules' -count=1 -v
go test ./internal/service/ -run 'Settle|Recompute|Revive|Clamp' -count=1
go test ./internal/domain/ -count=1
go vet ./... ; go build ./...
```

RED 记录（实现前，stub 直接返回上报结果）：

```
--- FAIL: TestClampSettleToVerifiedScoreDoesNotRaiseStars
    余量内抬分不得提星：核验分 16915 对应 1 星，实际拿到 2 星
```

## 4. 实际结果

- 定向（F1/F2/F3）：全部 PASS（5.33s），含 `TestClampSettleToVerifiedScoreDoesNotRaiseStars`（钳到 9246 → 1 星、掉落 36 金币）、核验更高不钳、不一致上报被拒。
- `Settle|Recompute|Revive|Clamp` 子集：ok（55.755s）。
- `./internal/domain/` 全量：ok（25.069s）。
- `go vet ./...` 与 `go build ./...`：无输出。
- 提交：`11e3eca7a`（F1）、`e04aea423`（F2/F3）。

## 5. 遗留风险

- 全量 `go test ./internal/service/` 在本机无法完成：两次运行分别 900s / 1203s 超时（共用测试库连接耗尽、`openTestService` 卡在 `Pool.Ping`）。其中 `TestTxMidwayFailures/StartBattle扣体力失败`（`user_wallets` 不存在）已在干净 HEAD worktree 上复现，与本次改动无关。
- 钳制只在核验成功（哈希相符）时生效：空哈希的 enforce 已拒发；shadow/off 档仍按上报分记账，是既有设计（t138 范围）。
- 钳制的结算 e2e 依赖 DB，本机未能跑通全量；已由纯函数单测覆盖判定逻辑。
- 若未来 waves 进入星级/掉落/胜利判定，`TestReplayStatsMismatchesIgnoresWaves` 会红，提醒重新评估。
