# 2026-12-15 laiyipao 内容权威 PRD 待办侦察审计

> 性质：只读侦察。对照 PRD 的 Requirement(R1–R11)、不变量(I-1…I-12)、Deferred/Outstanding，
> 核验 12-15 三笔已提交（D1 表权威 `bb5e023fa`、D2 burn_cloud `973dbbb0d`、D1 回归修复 `824750be9`）
> 的真实完成状态。只写本审计文档；不改业务源码、不提交 git。

## 判级定义

- **已做**：代码/测试/文档已落地并有守卫，与 PRD 目标一致。
- **正常0**：PRD 明确 Deferred / 非本轮范围，无缺陷，但可作为下一轮正当候选。
- **真缺陷 P1**：影响正确性/一致性，可导致线上误判，需优先立项。
- **真缺陷 P2**：文档/注释陈旧或守卫缺失，不影响即时正确性，但会误导后续维护。

## 基线快照（git，main，工作树 clean）

新 → 旧：`824750be9`(D1回归修复) → `81eb5941e` → `c66bf38c0` → `bfa615b85` →
`79f3ee34e` → `2714a761d` → `bfbcecb35` → `48b412a39` → `709a950e6` →
`623324fb2` → `da5c50567` → `973dbbb0d`(D2 burn_cloud) → `bb5e023fa`(D1 表权威)。

- `bb5e023fa`：16 文件，新增 `level_authority.go`(+243)、重写 `level_authority_test.go`、新增 `table_authority_test.go`(+109)，改 `service.go`/`adminapi.go`/`adminviews.go`/`LevelsView.vue`/`config.go`/`routes.go`/`stats.go`。
- `973dbbb0d`：11 文件，新增 `burn_cloud.test.ts`(+200)，改 `elements.ts`/`engine.ts`/`engine_combat.go`(+代码)/`elements.go`/`engine.go`/`reaction_specs.json`。
- `824750be9`：D1 回归修复，`service.go` gameConfig 增 `base.Version=""` 并贯通 ctx。

## 一、Requirements 逐项判定

| 项 | 判级 | 证据（文件:行号） | 说明 |
|---|---|---|---|
| R1 玩家关卡读取走表 | **已做** | `laiyipao/server/internal/service/level_authority.go:54-85`（load 读 levels 表）；`service.go:1618-1633`（gameConfig 合并表摘要）；`table_authority_test.go:48`（`TestTableAuthorityLoadsPlayerLevelsFromTable`） | 玩家配置路径已以表为来源 |
| R2 读库策略 + 失效 | **已做** | `level_authority.go:112-185`（30s TTL `:122`、`invalidate` `:125-130`）；`service.go:1618-1633`（读失败且无缓存退回生成器，保留「绝不失败」） | Outstanding 问 "选哪种" 已落地为「进程内缓存 + 失效」，降级语义明确 |
| R3 回执字段 | **已做** | `adminapi.go:202-203`、`adminapi.go:295-296`（`PlayerAuthority`/`AppliedToPlayers` 表权威值） | — |
| R4 测试改写 + E2E | **已做** | `level_authority_test.go:15`（`TestLevelTableIsPlayerSource`，`wantHP=987654` `:19`，`/config` 断言 `:39`）、`:55`（`TestAdminUpdateLevelDeclaresAppliedToPlayers`，`applied_to_players=true` `:64`、`player_authority="table"` `:66-67`）；`table_authority_test.go:68,102` | 原 characterization 测试已改为生效断言，并有「后台改→玩家读到」E2E 链 |
| R5 版本化 | **真缺陷 P1（未做）** | `laiyipao/server/internal/service/recompute_engine.go:50`（仍 `RecomputeEngineVersionWholeBattle = "whole-battle/v2"`），`:47-49` 仅记 v1→v2，无关卡进权威后的 v3 | 见「重点发现 A」。AE4 未满足 |
| R6 burn_cloud 火区 | **已做** | `laiyipao/miniapp/src/game/elements.ts:185-204`（aoeRadius 100 `:197`）；`server/internal/domain/elements.go:213-224`（`ReactionBurnCloud` AoeRadius 100）；`engine_combat.go:655-660,839-849,854-897`；`engine.ts:2033-2093`；`burn_cloud.test.ts`、`engine_combat_test.go:532`（`TestBurnCloudIsFixedAreaDot`） | 决策 A1 已实际拍板「做火区」，DoT 实体 + 双端镜像落地（原 Deferred 已兑现） |
| R7 corrosion_spread 清楚 + 改注释 | **已做（TS 侧）** | `elements.ts:110,116-120`（注释已更新）；`reaction_specs.json` canonical 含 `aoe_radius:120 / spread_stacks:1` | Go 侧残留见 I-12 |
| R8 双端契约 | **已做** | `reaction_contract.test.ts:1-20`（以 `reaction_specs.json` 为唯一仲裁者）；`server/internal/domain/reaction_contract_test.go` 存在；`elements.go:213-224` 与 TS/canonical 数值一致 | AE5 满足 |
| R9 override 数据层 | **部分已做** | `level_authority.go:55-58`（SELECT 已含 `base_hp/difficulty/wave_count/energy_cost/star_targets/terrain_config`）；`levelgen.go:437-452`（生成器仍按公式算，缺省走公式不变） | 4 个数值字段已可覆盖；敌人配比/波次间隔（`level_waves.spawns` JSONB，`migration/00002_game_config.sql:22-25`）尚无逐关旋钮；后台表单属 PRD 明确 Deferred（正常0） |
| R10 100 关基线重跑 | **真缺陷 P2（未做/无证据）** | `difficulty.test.ts:178`（3 星 89/2 星 7/1 星 4）、`no_deadlock.test.ts:228`（`INTENTIONAL_WALLS=Set([96])`）、`docs/projects/laiyipao/05-已知限制.md:569`（99/100）；三处最后改动均早于 D2，`973dbbb0d..HEAD` 无「基线/重跑/100关」提交 | burn_cloud 新增真实 DoT，缺显式重跑证据；默认构筑是否触发需实测确认 |
| R11 文档同步 | **真缺陷 P2（未做）** | `docs/projects/laiyipao/04-决策记录.md:35-41`（仍推荐 (b)）、`:143`（仍「D1 已实施 (b)」）；`docs/work/cross/research/2026-12-14-next-evolution/04-laiyipao-opportunities.md:113`（仍「推荐 (a)」未标已拍板） | D1 已改走 (a)，文档口径未同步，见 I-10 |

## 二、不变量逐项判定

| 不变量 | 判级 | 证据（文件:行号） | 说明 |
|---|---|---|---|
| I-1 玩家来源测试改名断言 | **已做** | `level_authority_test.go:15,19,39` | 由「拿不到」改「拿到」 |
| I-2 回执测试改名断言 | **已做** | `level_authority_test.go:55,64,66-67` | 生效口径 |
| I-3 列表行落值 | **已做** | `adminapi.go:202-203` | — |
| I-4 单关回读落值 | **已做** | `adminapi.go:295-296` | — |
| I-5 字段注释改口径 | **真缺陷 P2（残留）** | `adminviews.go:98-105` 仍写「路线 b：生成器继续权威」「后台改的只是 `levels` 表这张规划记录」「玩家侧关卡由纯函数 `domain.GenerateLevel` 产出」「不影响线上」「只有点开某一关才能知道它不生效」；同文件 `:46-47` 已加新 D1 注释但未覆盖旧块 | 与 D1 表权威直接矛盾，会误导维护者 |
| I-6 保存文案 | **已做** | `LevelsView.vue:264-265`（「已保存，玩家侧下次刷新生效」）；全仓 grep 无「不影响线上玩家」残留 | — |
| I-7 列表页说明 | **已做** | `LevelsView.vue:370-372`（「本页编辑写入 `levels` 表，保存后即生效」） | — |
| I-8 弹窗 alert | **已做** | `LevelsView.vue:511`（「这些修改写入关卡表，保存后对玩家生效」） | — |
| I-9 读库语义 + 失效 | **已做** | `service.go:1596-1609`（策略注释）、`:1618-1633`（每次读表 + 哈希）、`:1636-1646`（`staticConfig` 仅静态部分 `sync.OnceValue`，动态关卡不进 Once） | 「绝不失败 + 全局纯静态」已被「静态部分 Once + 动态关卡缓存读表」取代，符合 R2；降级明确 |
| I-10 决策留痕 | **真缺陷 P2（未做）** | `04-决策记录.md:35-41,143` 未追加「2026-12-15 推翻 (b)」；PRD Outstanding 建议「追加而非覆盖」 | AE8 未满足 |
| I-11 整局重算版本化 v3 | **真缺陷 P1（未做）** | `recompute_engine.go:50`（仍 v2），`:156`（`RecordRecompute` 用该版本） | 见「重点发现 A/B」 |
| I-12 反应注释同步 | **真缺陷 P2（Go 侧残留）** | `server/internal/domain/elements.go:171-172` 仍写「余下 2 条反应仍无特殊效果：burn_cloud 的持续火区、corrosion_spread 的层数传播」；同文件 `:167-170` 已更新 steam_burst/overheat；TS 侧 `elements.ts:116-120` 已修 | Go 侧与已实现事实矛盾 |

## 三、重点发现（可据实立项的真缺口）

### A. 【P1】结算/整局重算仍走纯生成器关卡，未对齐表权威

- 证据：`laiyipao/server/internal/service/game.go:253`（`gl := domain.CachedLevel(tok.LevelID)`）→ `:257`（`domain.ValidateSettle(tok, gl, in, ...)`）、`:437`（`s.recomputeEngine(ctx, userID, tok, gl, buildRaw, in)`）。
- `domain.CachedLevel` 定义：`laiyipao/server/internal/domain/levelgen.go:811-816`，返回 `levelCache()[levelID-1]`；`levelCache` 由 `:806` `GenerateAllLevels()` 驱动的纯生成器（`:819-823`），**不读 levels 表**。
- 后果：D1 只把「玩家读取配置」路径改成表权威，但「结算校验 + 整局回放重算（I-6 真伪判定）」仍用生成器关卡。运营用后台改表（如 `base_hp`）后，玩家在改后关卡上打的局面，服务端用旧公式关卡回放核验 → `replay_hash` 不符 → 在 enforce 模式下合法结算可能被拒，或被误标引擎漂移。这是 D1 表权威的**语义不完整**，比版本号问题更根本。
- 关联：与 I-11（R5）同源 —— 重算输入变了却没升版本。建议同一轮一并处理：结算/重算路径改用与玩家端一致的关卡来源（表权威 + 缓存），并引入 `whole-battle/v3`。
- 兼容性：旧战报需保留 v2 台账、兼容窗口内不放宽 enforce / I-6（PRD AE4）。

### B. 【P1】I-11 / R5 引擎版本仍 v2

- 证据：`recompute_engine.go:41-50`，常量仍 `whole-battle/v2`，注释只记 v1→v2（t41 反应溅射），`:156` `RecordRecompute` 引用。
- 判据：关卡进入权威后整局重算输入变化，须升 v3（PRD 明示「如 v3」）；历史 v2 台账原样保留。

### C. 【P2】文档/注释四处陈旧（误导维护，不影响即时正确性）

1. `adminviews.go:98-105`（I-5，见上表）—— 后台字段注释仍写生成器权威。
2. `server/internal/domain/elements.go:171-172`（I-12）—— Go 侧反应注释仍称两条反应「仍无特殊效果」。
3. `docs/projects/laiyipao/04-决策记录.md:35-41,143`（I-10/R11）—— 仍推荐/标注 D1 走 (b)，未追加推翻留痕；`:144` 仍写「burn_cloud 火区仍待拍板」（火区已实现）。
4. `docs/work/cross/research/2026-12-14-next-evolution/04-laiyipao-opportunities.md:113`（R11）—— 仍「推荐 (a)」未标已拍板。

### D. 【P2】R10 100 关基线未重跑

- 三份基线（`difficulty.test.ts:178`、`no_deadlock.test.ts:228`、`05-已知限制.md:569`）最后改动早于 D2（2026-12-15），无重跑提交证据。
- burn_cloud 已产生真实 DoT（`engine_combat.go:854-897`）。默认构筑取前 4 active 槽（火 id1/2/3 + 冰 id4，`ACTIVE_SLOTS=4`；见 `smoke_levels.json`），无 corrosion，推测默认基线大概率不触发 burn_cloud——但**仅为推测，无实测**。立项需显式重跑并把 3 星分布/`[96]` 墙/99-100 结论登记。

## 四、下一轮候选立项建议（按优先级）

| 优先级 | 候选 | 判级依据 | 范围建议 |
|---|---|---|---|
| 1 | **结算/重算路径对齐表权威 + I-11 引擎 v3** | 重点发现 A、B（P1） | `game.go:253,437` 改用与玩家端一致的关卡来源；`recompute_engine.go:50` 升 `whole-battle/v3`；旧 v2 台账保留、兼容窗口不放宽；补 RED→GREEN 守卫 |
| 2 | **R10 100 关基线显式重跑/重标定** | 重点发现 D（P2） | 重跑 `no_deadlock.test.ts`/`difficulty.test.ts`，确认 3 星 89/7/4、`[96]`、99-100；偏差登记为新基线 |
| 3 | **文档/注释四处口径同步（I-5/I-10/I-12/R11）** | 重点发现 C（P2） | `adminviews.go:98-105`、`elements.go:171-172`、`04-决策记录.md:35-41,143-144`、04 报告 `:113`；D1 决策演进用「追加推翻」保留留痕 |
| 4 | **D5 按波次轮换地形** | **正常0**（PRD Deferred，`04-决策记录.md:147` 明确「按波次轮换未做，需引擎感知波次，TS+Go 双端」） | 正当下一轮候选，较大工程；不属本轮缺陷 |
| 5 | **逐关 override 后台交互（表单/校验/审计）** | **正常0**（PRD `:102` 明确 Deferred） | 数据层已具备 4 字段覆盖；UI 可继续用现有编辑弹窗 |
| 6 | **override 敌人配比/波次间隔细粒度字段** | 正常0（R9 未完成部分） | 需扩 `level_waves.spawns` 语义，哈希/回归面随之增大，PRD Outstanding 提醒先定字段范围 |

## 五、结论

- D1（表权威）与 D2（burn_cloud）主体已落地，I-1…I-4、I-6…I-9、R1…R4、R6…R8 有测试/代码佐证。
- **真实未完成的 P1 缺口**：I-11/R5 引擎版本未升 v3，且更根本的是**结算/重算路径仍用纯生成器关卡**（`game.go:253,437`），与 D1 表权威语义不一致 —— 这是最值得下一轮立项的项。
- **P2 缺口**：R10 基线重跑、I-5/I-10/I-12/R11 文档注释同步。
- **正常0 候选**：D5 波次轮换地形、override 后台交互、override 细粒度字段 —— PRD 明确 Deferred，非缺陷。
- 本轮侦察未修改任何业务源码，未执行 git 提交/分支操作。

## 2026-12-16 复核：上面的缺口已全部关闭

原结论保留不动，只追加现状（「追加不覆盖」）：

| 项 | 现状 | 证据 |
|---|---|---|
| A 结算/整局重算表权威 | **已修** | `82a9a8486`：开战与结算同源走 `s.PlayerLevel`（`game.go:88,262`） |
| B I-11 / R5 引擎版本 | **已修** | `82a9a8486`：`RecomputeEngineVersionWholeBattle = "whole-battle/v3"` |
| C 文档/注释口径（I-5/I-10/I-12/R11） | **已同步** | `1e5f821f5`：`adminviews.go`、`adminapi.go`、`elements.go`、`04-决策记录.md`、04 机会报告 |
| D R10 100 关基线 | **已复跑** | 2026-12-16 `difficulty.test.ts` + `no_deadlock.test.ts` 15 条全绿，口径未漂移，记于 `05-已知限制.md`（`e7b3b9f78`） |

仍未动：D5 按波次轮换地形（PRD Deferred，正常 0）、override 后台交互与细粒度字段。

## 2026-12-20 再复核（t571）：R5/I-11 状态确认 + v3 之后算法变更的版本化判定

上面「重点发现 A」与主表 R5（`:32`）、I-11（`:54`）仍标「真缺陷 P1（未做）」是 2026-12-15 当时的历史快照；12-16 复核表（`:110`）已记「已修 `82a9a8486`」。本次再确认并补齐「v3 之后算法是否又发生未版本化变更」这一前两轮未覆盖的问题，结论如下（原条目保留不动，以本段为准）：

1. **当前真实状态**：`laiyipao/server/internal/service/recompute_engine.go:54` 为 `RecomputeEngineVersionWholeBattle = "whole-battle/v3"`（非主表所记 v2）；`recompute_engine_version_test.go:19` 的 `TestRecomputeEngineVersionIsV3` 用**字面量** `"whole-battle/v3"` 钉死（非同义反复），版本回退或凑提交升 v4 都会使其变红。`recompute_engine.go:160` 台账写入 `EngineVersion` 取该常量。故主表 R5/I-11 的「未做」口径已过时，实测判定为**已修复、无待办**。

2. **v3 之后（82a9a8486 之后）影响重算的算法变更逐条判定**——均不满足「双端口径演进改变合法 replay_hash」的升版本条件，故**不升 v4**：

   | 提交 | 变更 | 判定 |
   |---|---|---|
   | `91a6d36c1` | 削甲夹取 `domain/engine_combat.go` effectiveArmor | 服务端向客户端 `engine.ts` 对齐的 bug 修复；修复前服务端算错导致合法战报被误拒，客户端口径一直正确，合法 hash 值未变 |
   | `866783409` | seed 表权威下发链路 `game.go` | 修 `/config`、`/levels/:id`、battle token、replay 四处 seed 不一致（下发链路 bug），同为向表权威对齐，非重算口径演进 |
   | `9a1dbbfdc` | 最短时长/通关判据 `domain/battle.go` ValidateSettle | 改的是结算校验（enemiesResolved），不进重算引擎输入（`domain.ReplayWithExtraBaseHp` 入参为 gl/build/seed/cardpicks），不影响 replay_hash |
   | `db8b835b2` / `4c3d523ad` | CodeQL 整数窄化 / 技能升级读路径性能 | 边界防护与性能优化，正常输入下结果不变 |

   先例：`12f4a9845` 复活局 replay_hash 重算同口径修复亦未升版本，处理一致。

3. **反证**：临时把常量改为 `"whole-battle/v4"` 后 `TestRecomputeEngineVersionIsV3` 实测 FAIL（报告期望字面量 v3），还原后文件 SHA256 前后一致（`AE4760A6...`）。证明「为凑提交强行升版本」会被守卫挡住，与本次「不升版本」判定互为印证。

4. **文档同步**：`docs/projects/laiyipao/04-决策记录.md` 无 v2/v3 版本推荐；D1 推荐已在 `:44-49` 追加 2026-12-15 推翻说明（改走 (a) 表权威），无因本次判定而过时的推荐需更正。

本次未修改任何产品/测试代码，只更新本审计结论并留 note（`2026-12-20-068`）。

## 2026-12-20 复核（t642）：R10 100 关难度/死锁基线重跑

主表 R10（`:37`）的「真缺陷 P2（未做/无证据）」与 89/7/4 是 2026-12-15 的历史快照。本次按任务重跑并登记实测（原条目保留不动，以本段为准）：

- 命令与结果：`cd laiyipao/miniapp && npx vitest run src/game/difficulty.test.ts src/game/no_deadlock.test.ts` → `Test Files 2 passed (2)`、`Tests 16 passed (16)`。
- 实测：**3 星 96 / 2 星 3 / 1 星 1**；won 99 / lost 1；唯一 lost = 关 96（单点墙：关 95 与关 97 均 won）；`INTENTIONAL_WALLS = Set([96])`。2 星关 68/96/99，1 星关 82。
- 对比：主表 89/7/4 → 现 96/3/1。判定为**文档过期**，不是生成器回归：
  `cd laiyipao/server && go run ./cmd/vectors -check` 三份导出全部 OK（`reaction_specs.json` 7 条反应、`smoke_levels.json`、`level_seeds.json` 100 关种子表）；
  `reaction_contract.test.ts` 73 条全绿；`docs/projects/laiyipao/05-已知限制.md:96` 已记 96/3/1，并说明 89/7/4 是 burn_cloud 火区（2026-12-15）实施前的旧口径。
- 基线守卫：`difficulty.test.ts` 与 `no_deadlock.test.ts` 均已把 96/3/1、lost `[96]` 钉死，后续漂移会显式变红。
- 本次未改产品/测试代码；证据 note：`docs/work/laiyipao/notes/2026-12-20-083-r10-100-level-baseline-rerun.md`。

## 2026-12-20 再复核（t647）：R10 判级更新为「已做」

t642 段（`:139`）已重跑并钉死 96/3/1 口径，主表 R10（`:37`）与复核表 `:112` 仍停留
「真缺陷 P2（未做/无证据）」/「已复跑」的历史记载。本次按 t647 任务在 miniapp 侧**独立重跑**
并跑全门禁，按「追加不覆盖」惯例把判级正式更新为 **已做**（原条目保留不动，以本段为准）：

- 判级：R10 100 关基线重跑 —— **已做**（无确定性回归，无需修生成器/数据）。
- 独立重跑证据：`npx vitest run --config vitest.config.ts src/game/difficulty.test.ts src/game/no_deadlock.test.ts`
  → `Test Files 2 passed (2)`、`Tests 16 passed (16)`；两套逐关日志各 100 行一致，
  star3=96 / star2=3 / star1=1，won 99 / lost 1，2 星关 68/96/99、1 星关 82，唯一 lost 关 96
  （单点墙：关 95/97 均 won）。与 t642 实测逐关一致。
- 门禁：`npm run type-check` EXIT=0；`npm run type-check:test` EXIT=0；全量 `npm test`
  → `Test Files 307 passed | 1 skipped (308)`、`Tests 2725 passed | 2 skipped (2727)` EXIT=0。
- 89/7/4 是 burn_cloud 火区（2026-12-15）实施前的历史快照；现行 96/3/1 已由
  `05-已知限制.md:96` 记录，且被 `no_deadlock.test.ts:274-288` 钉死（漂移显式变红）。
- 本次未改产品/测试代码；证据 note：`docs/work/laiyipao/notes/2026-12-20-085-r10-baseline-rerun-t647.md`。

## 脱敏声明

本审计只含仓库相对路径与行号，不含任何密钥、令牌、口令、真实域名/IP、主机名、SSH 端口、个人姓名/邮箱/手机、本机绝对路径或私人目录。符合 AGENTS.md「Secrets & Environment Data」约束。
