# R126 结算重算按整局战绩判真 + 结算守恒校验

- 元数据补录（t267）：任务 R126（台账标题编号；AgentTeams 任务号未在台账中记录） ｜ attempt 未记录（原台账未记录） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（文件名） ｜ 父提交 未记录（多提交，见 §6） ｜ 判定 未记录（原台账未给 PASS/FAIL）

- 任务：t126（work，captain 指派）
- 子项目：laiyipao/server（Go）
- 分支基线：44a3a2f3c
- 脱敏级别：0 真值（不写数据库地址/账号；本机无 PostgreSQL 实例）

## 1. 缺陷背景（依据）

t112/t125 只读审计的 H-1：`SettleBattle` 的整局重算只比对 `replay_hash`。哈希相符时，引擎已算出的
`Stats`（kills / leaked / hp_left / score / duration）从不与客户端上报比较；空哈希在任何档位都直接放行。
构造 `{"result":"win","kills":maxKills,"leaked":0,"hp_left":BaseHP,"score":MaxScore,"replay_hash":""}`
即可在 `tokens_used=0` 的情况下拿到星级、钥匙、能量、战利品与任务进度。

同一审计的相邻发现：

- `ValidateSettle` 没有校验 `kills + leaked <= maxKills`（`domain/battle.go` 注释声称区间校验已保证守恒，不成立），
  也没有 `kills > 0 => shots > 0`、胜利局 `hp_left` 与漏怪的一致性约束。
- M-2：失败局也会推进 `max_stage` 任务指标，成就「通关第 N 关」可在失败局完成。
- L-1：放弃战斗按当前 `EnergyCost` 退体力，而不是按 `battle_start` 的实扣额。

captain 拍板（m02804 / m02869）：哈希相符时比对 Stats（小容差）并在 enforce 档拒发+写台账；空哈希在
enforce 档 fail-closed、shadow/off 计数告警；score_rules 本轮只记录不硬拒；`settle_recomputes.mode` CHECK
扩到含 off；M-2、L-1 一并修复。

## 2. 改动（源码）

1. `internal/service/recompute_engine.go`
   - 哈希相符后调用 `replayStatsMismatches`：kills / leaked / hp_left 精确比较；score 容差 `5% + 100`；
     duration 容差上限 `2x + 30s`。
   - 不符与哈希不符共用 `recordWholeBattleMismatch`：写 `settle_recomputes` 台账；enforce 档返回
     `ErrReplaySkillsMismatch`；shadow/off 打印 stderr 告警。
   - 空 `replay_hash`：`enforce` 档直接拒绝（错误包装 `ErrReplaySkillsMismatch`），shadow/off 计数告警放行。
     刻意不写台账：空哈希不是「算出来的不符」，写台账会污染不符率，也可被刷来稀释或触发熔断。
2. `internal/service/recompute_gate.go`：off 档返回 `Mode: off` 的完整 decision，避免 `RecordRecompute`
   把合法的 off 行降写成 shadow。
3. `migrations/00043_settle_recomputes_mode_off.sql`：`chk_settle_recomputes_mode` 扩为
   `off / shadow / enforce`。
4. `internal/domain/battle.go`：`kills > 0 && shots == 0 -> ErrInvalidHitRate`；
   `kills + leaked > maxKills -> ErrTooManyLeaked`；胜利局 `hp_left <= 0 -> ErrInvalidField`；
   胜利局不得「全部漏怪」（`leaked >= maxKills` 等价于零击杀的胜利，空关卡除外）。
   同步修正第 8 步里「守恒由上界保证」的过期注释。
5. `internal/domain/replay.go`：`ReplayStats` 增加 `HPLeft`（`ReplayWithExtraBaseHp` 填 `BaseHP`），
   使 hp 可比。
6. `internal/service/game.go`（M-2）：任务进度仅在 `res.Win` 时累加 `max_stage`，失败局不再推进。
7. `internal/service/battleabandon.go`（L-1）：退体力改为 `SUM(-delta)` 聚合 `wallet_flows`
   （`reason='battle_start' AND ref_id=<token>`），无流水行才回退当前价。
8. `laiyipao/README.md`：迁移数 42 -> 43（readme_drift_test 守卫）。

## 3. 测试

- 新增 `internal/domain/settle_conservation_test.go`：4 个用例（前 3 个先 RED，改前实测全 FAIL）：
  超总漏怪、`kills>0` 且 `shots=0`、胜利局 `hp_left=0`；补充的胜利局全部漏怪
  （`TestValidateSettleRejectsWinWithAllEnemiesLeaked`，c96789787）。
- 新增 `internal/service/recompute_mode_fixture_test.go`：`useRecomputeMode` 夹具（改 Cfg 后必须
  `initRecomputeGate`）、`fillHonestStats`。
- 新增 `internal/service/recompute_stats_compare_test.go`：`replayStatsMismatches` 各维度容差边界的
  纯单测（无需数据库）。
- 适配：`recompute_engine_test.go`、`revive_recompute_test.go`、`recompute_live_test.go`、
  `recompute_engine_report_test.go`、`recompute_config_drift_test.go`、
  `challenge_replay_skills_test.go`、`concurrency_test.go`、`fixture_test.go`、
  `domain/battle_validate_test.go`。
- 语义变化（有意）：哈希相符但战绩不符现在会被 enforce 拒
  （`TestSettleRecomputeCountersDistinguishAllBranches` ① 改为期望 `ErrReplaySkillsMismatch`）；
  空哈希在 enforce 被拒（`TestEmptyReplaySkillsStillPasses` 增 enforce 子测）。
  其余既有结算用例使用真哈希，语义不变。

## 4. 验证（实际结果）

- `go vet ./...` -> 通过（无输出）。
- `go test ./internal/domain/` -> ok。
- `go test ./internal/service/ -run 'TestReplayStatsMismatches|TestRecomputeGate|TestStrictness|TestRecomputeMode|TestSetRecomputeModeRejectsGarbage'`
  -> ok。
- `go test ./internal/service/` -> 303 条 FAIL，全部是「建一次性库失败」的数据库连接错误（本环境无
  PostgreSQL），没有其它失败；数据库契约测试留 CI 执行。
- 未在真实 PostgreSQL 上跑结算 e2e（本环境不可用，如实记录，未谎报全绿）。

## 4.5 结果（t267 补录）

原台账无独立结果节；§4 验证结论：`go vet ./...` 通过；本机无 PostgreSQL，结算 e2e 未跑（如实记录，未谎报全绿，:76）。

## 5. 遗留风险

- score_rules 未与 `battle_tokens` 绑定：客户端上报的 `elements_used`/`card_picks` 版本漂移只记录不拒
  （captain 决定本轮不动）。
- shadow/off 档空哈希只有计数与 stderr，没有台账。
- M-2 / L-1 的数据库测试在无 PostgreSQL 环境跳过，仅靠编译、静态审查与既有用例。
- 迁移 00043 需随部署执行。

## 6. 提交记录（2026-12-23 台账索引核对补充）

本组交付共 6 个提交，主题里带 R126 / H-1 标记（历史提交不带任务号；不改写历史）：

- `4130f0f1b` fix(laiyipao): 结算重算按整局战绩判真与守恒校验（H-1）
- `f80ac22c7` test(laiyipao): 结算战绩比对/空哈希档位夹具与契约适配
- `8d88a741b` docs(laiyipao): R126 结算战绩判真台账
- `b0d8d5e51` fix(laiyipao): 胜利局不得全部漏怪并同步迁移数（R126 补充）
- `c96789787` test(laiyipao): 胜利局全部漏怪的守恒用例（R126 补充）
- `3962dde9d` docs(laiyipao): R126 台账补充胜利局守恒校验

⚠️ 本文开头的 `44a3a2f3c` 是**分支基线**（开工时的 HEAD），不是本任务的交付提交。
