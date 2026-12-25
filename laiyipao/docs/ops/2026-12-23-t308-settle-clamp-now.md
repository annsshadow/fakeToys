# t308 结算钳制 now 一致性与 shadow 档说明

> 元数据补录（t396，来源：团队任务记录与提交历史）：
> 任务 t308 · attempt e3fb20cc-02b7-4320-a2ed-da58feedd748 · 执行主体 lyp-owner · 日期 2026-12-23 · 状态 completed。
> 独立结果：不可证（无独立验收任务记录），不得硬填。

## 目标

按 t304 复验遗留收口 laiyipao 结算钳制：

1. 钳制路径沿用本次结算的同一个 `now`，避免极端过期/时钟边界下核验与结算判断不一致；
   补一条过期边界用例（`now` 越过有效期时行为一致且 fail-closed）。
2. 评估 shadow 档「超余量不钳制」是否有意为之，写明结论。
3. 评估 F3 的源码文本守卫是否需要行为断言（任务标注非必须）。

## 依据

- `laiyipao/server/internal/service/game.go`：`SettleBattle` 原先在两处各自调 `time.Now()`：
  首次校验（原 :304）与核验后的钳制重校验（原 :490，`clampSettleToVerifiedScore`）。
  两次调用之间若跨过 `battle_tokens.expires_at`，同一个请求会得到两种有效期结论。
- `domain.BattleToken.IsUsable(now)`（`domain/battle.go:170`）是有效期判据，
  `ValidateSettle` 与钳制重校验都走它。
- t269/F1：核验分低于上报分时按核验分重算星级与掉落（`clampSettleToVerifiedScore`）。

## 改动

- `game.go:307`：`now := time.Now()` 只取一次。
  - `:308` 首次校验：`domain.ValidateSettle(tok, gl, in, limits, now)`。
  - `:499` 钳制：`clampSettleToVerifiedScore(..., now)`（函数内 `:799` 重校验也用这个 now）。
- `game.go:486-497` 注释补 shadow/off 档说明（见下）。
- `recompute_stars_test.go:83` 新增 `TestClampSettleToVerifiedScoreFailsClosedWhenExpired`：
  过期 token 下首次校验与钳制都返回 `ErrTokenExpired`，钳制不得保留上报结果继续发奖。
- F3：**不改**。`recompute_rules_source_test.go:17` 已钉住
  `recompute_engine.go` 必须出现 `s.gameConfig(ctx).ScoreRules` 且不得出现
  `domain.DefaultScoreRules()`。行为断言要注入 gameConfig 与 build snapshot 才能走到
  `recomputeEngine`，成本高于收益（任务已注明非必须）。

## 验证

- `gofmt -l internal/service/game.go internal/service/recompute_stars_test.go` → 无输出。
- `go vet ./...` → 无输出。
- domain 子集：`go test ./internal/domain/ -run 'Settle|Recompute|Revive|Clamp' -count=1 -v`
  → 55 个用例 PASS，0 FAIL，0 SKIP。
- service 子集：`go test ./internal/service/ -run 'Settle|Recompute|Revive|Clamp' -count=1`
  → 79 个用例 PASS（本机有 PostgreSQL，共享库 fixture 真实建库），包级 `ok`（57.0s）。
- 新用例与既有钳制用例一起跑：`TestClampSettleToVerifiedScore*` 2/2 PASS。

## 遗留风险

- 单一 `now` 只覆盖 `SettleBattle` 内的这一对判断；`bumpTasks`（`game.go:1465`）仍用
  自身的 `time.Now()` 计算任务日期，这与 token 有效期无关，本轮未动。
- shadow/off 档在「算出来但不一致」时 `verified` 为 nil，因此不钳制：
  **有意为之**。这两档只观测/记账，不改玩家可见结果；钳制只在哈希与引擎一致时生效，
  此时它是纠错（余量不得提星）而不是处罚；enforce 档的不符由
  `recordWholeBattleMismatch` 拒发。已写进 `game.go` 注释与本节。
- F3 仍是源码文本守卫：它防的是「表达式被改回写死」，行为断言无法覆盖配置注入的全部组合。
- 本机 PostgreSQL 可用性与 CI 不同；CI 用 trust 认证的 laiyipao 库（见 laiyipao-ci.yml）。
