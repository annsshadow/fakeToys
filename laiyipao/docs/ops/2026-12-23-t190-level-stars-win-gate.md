# t190 失败局不再抬高星级 / 最佳分

- 元数据补录（t267）：任务 t190 ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（文件名） ｜ 父提交 未记录（原台账未声明） ｜ 判定 未记录（原台账未给 PASS/FAIL）

## 1. 问题（t184 审计发现）

`SettleBattle` 的 `level_stars` upsert（`internal/service/game.go`）对
`stars` / `best_score` 无条件 `GREATEST`：

- `stars` 来自 `res.Stars`，由 `battle.go` 的 `computeStars` 按**分数**独立重算，
  失败局同样可以 > 0；
- 选关页把 `stars > 0` 当「已通关」（`stage.vue` 的 `cleared = starOf > 0`），
  于是**一局高分失败**就会把没通的关永久显示成已通关（`me.vue` 总星数、
  章节总览、清章体力预算同样受影响）；
- `best_score` 当前没有读取方（grep 只有 `game.go` 与测试），但语义同样只属于胜利。

`clears` 本来就用 `boolToInt(res.Win)`、`min_power_clear` 失败局为 0，
所以整条 upsert 在失败局跳过与逐列门控结果一致，且失败局不再留下任何星级行。

## 2. 修法

`internal/service/game.go`：把 `level_stars` 的 upsert 整段放进 `if res.Win { ... }`，
并补注释说明理由。`user_progress.max_stage`（`applyProgress` 的 CASE）与任务
`max_stage`（仅 `res.Win` 时 `taskDeltas["max_stage"]`）保持不变。

## 3. 测试（`internal/service/level_stars_win_gate_test.go`，4 条断言组）

- `TestSettleLossDoesNotRaiseLevelStars`（RED）：P0 失败局不得新建星级行；
  P1 先真胜利 1 星，再失败且分数够 2 星 → `stars`/`best_score`/`clears`/`min_power_clear` 全部不得变。
- `TestSettleWinLevelStarsMatrix`（正向不变量）：首胜 2 星 → `NewMaxStage=1`；
  重打低分胜利 → 星级与最佳分不降、`clears+1`、`min_power_clear` 取更小、成就 `max_stage` 进度仍为 1。
- `TestSettleLossDoesNotBumpMaxStage`：先胜第 1 关，再把进度置 19，于第 20 关失败 →
  `user_progress.max_stage` 与响应 `NewMaxStage` 均为 19、`ach_reach_20` 进度不变、日/周 `clears` 任务不变。
- 既有 `TestFailSettleDoesNotBumpMaxStage`（t182）继续覆盖失败局不推进 `max_stage` 指标。

## 4. RED / GREEN 实测（真实 PostgreSQL 16）

- RED（修复前）首条失败断言：
  `level_stars_win_gate_test.go:76: 失败局不得新建星级行：{Stars:2 Best:19502 Clears:0 MinPower:0}`
- 同期 `TestSettleWinLevelStarsMatrix` 在修复前即 PASS（胜利语义不变）。
- GREEN（修复后）：上述 4 条用例全部 PASS。

## 4.5 结果与遗留（t267 补录）

- 结果：§4 RED/GREEN 实测（真实 PostgreSQL 16）中，修复后 4 条断言组用例全部 PASS（:39）。
- 遗留：原台账未单列遗留节；边界项见 §5「验证与边界」。

## 5. 验证与边界

- `gofmt -l` 无输出；`go vet ./internal/service/` 通过。
- 迁移端到端：`cmd/migrate` 在空库上完整跑到 00043 完成（含 00043 的 Up）。
- 本机无 PostgreSQL 时新用例会 SKIP；本轮用一次性容器库跑了真实断言。
- `min_power_clear = 0` 哨兵：语义未改（真实 0 战力胜利仍不记账，属已知局限，不在本任务改）。
- `best_score` 无消费者：只门控、不删除，保持最小改动。
