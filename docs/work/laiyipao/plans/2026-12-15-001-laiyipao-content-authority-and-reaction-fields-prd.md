---
date: 2026-12-15
topic: laiyipao-content-authority-and-reaction-fields
status: requirements
origin: next-evolution-audit/t10（合并 D1 + D2 + 04#4）
---

# laiyipao 内容权威与反应场 PRD

> 本单是**需求文档（requirements）**，不是实施计划、不是已完成记录。它把三件原本会被拆开、但本质是同一套「逐关覆盖 / per-level override」机制的需求合并到一份：
> 1. **D1**：把关卡权威从「纯函数生成器」升级为「`levels` 表成为权威」——**用户已拍板，明确推翻 `docs/projects/laiyipao/04-决策记录.md:35-41` 原 (b) 方案**。
> 2. **D2**：接受「重放性断裂 + 重跑 100 关平衡基线」的代价，并厘清 `corrosion_spread` 层数传播与 `burn_cloud` 火区的真实实现状态。
> 3. **04#4**：逐关难度调参——它正是 D1 落表之后的直接产物。
>
> 所有数字与行号均来自实际读文件（2026-12-15），不凭印象。本单不改任何业务代码。

---

## Summary

把 `levels` 表从「运营看得见、玩家拿不到的规划表」升级为玩家侧关卡的**唯一权威**，由此打开逐关难度调参（`04-laiyipao-opportunities.md` 条目 4/9 同机制）；同时接受这项改动带来的两条硬代价——关卡内容进入重放/配置哈希导致旧战报断裂、100 关平衡基线全部要重跑——并借机把反应表（`burn_cloud` / `corrosion_spread`）的实现状态与双端契约对齐、按 `whole-battle` 先例做引擎版本化。

**关键事实澄清（必须先读）**：`corrosion_spread` 的层数传播**早在 2026-10-20 已完整落地**（`laiyipao/miniapp/src/game/elements.ts:237-252`、`laiyipao/miniapp/src/game/engine.ts:1871-1874,1985-2012`、`laiyipao/server/internal/domain/engine_combat.go:629-635`、`laiyipao/server/testdata/reaction_specs.json:72-85`），并非待做项；反倒是同文件 `laiyipao/miniapp/src/game/elements.ts:116-117` 的注释仍写着「层数传播仍不存在」，属于**过时注释**。本单把「层数传播」标为已完成、把真正未实现的 `burn_cloud` 火区单列为需拍板项（见 `## Outstanding Questions`）。

---

## Problem Frame

**D1 的现状是「静默失效」。** `laiyipao/server/internal/service/level_authority_test.go:12-25` 用端到端实测刻画：运营 `PUT /admin/levels/1` 写入 `base_hp=987654` 后，库里与运营列表都显示改后值，但玩家侧 `GET /levels/1` 与 `/config` 拿到的仍是生成器的 `base_hp=1000`。玩家路径走纯函数 `domain.GenerateLevel`（`level_authority_test.go:95-96`），从不查库。运营界面完全看不出来改动没生效。

**原决策已被推翻。** `docs/projects/laiyipao/04-决策记录.md:35-41` 的原推荐是「(b) 生成器权威 + 改后台文案」，理由写着 (a) 表权威「要缓存与失效机制，且与 `LoadGameConfig`「绝不失败」的签名约定冲突」，代价估算 (b)≈半天、(a)≈2–3 周；`:143` 批注区记为「D1 已实施 (b)」。本次用户拍板改走 (a)，上述推荐、批注、以及所有基于 (b) 的测试断言与 UI 文案都成为**必须显式替换的不变量**（见 `## 不变量变更`，禁止悄悄改掉）。

**D2 的口径混乱。** 反应表特殊效果的「实现现状」注释（`elements.ts:96-126`）列了一张字段-消费者表，`:116-117` 断言 `burn_cloud` 火区与 `corrosion_spread` 层数传播「仍不存在」；但同文件 `:243-246` 与引擎 `:1871-1874,2000-2012` 已实现层数传播。服务端 canonical `reaction_specs.json:78-79` 也已含 `aoe_radius:120 / spread_stacks:1`。文档与实现对不上，会让后续维护者误判工作量。

**04#4 缺旋钮。** 难度是公式产物：`laiyipao/server/internal/domain/levelgen.go:430-457` 的 `difficulty = 1000 + 3200*globalProgress`（`:437`），`baseHP`（`:439`）、`waveCount`（`:440`）、`energyCost`（`:452`）全部由 chapter + progress 推出，没有任何逐关参数。已经出现过两次「公式修正」：`laiyipao/miniapp/src/game/difficulty.test.ts:169` 记录「3 星白送 → 改 StarTargetRatio」，`no_deadlock.test.ts:228` 记录 L96 单点墙例外。没有逐关旋钮，运营也调不了。

---

## Actors

- **A1（产品负责人）**：拍板 D1 走表权威、拍板 D2 中 `burn_cloud` 火区做/不做——本单已记录 D1 结论，D2 火区仍为待拍。
- **A2（服务端工程师）**：改玩家侧读取路径、缓存/失效、回执字段、重算版本化。
- **A3（客户端/引擎工程师）**：改 H5 引擎读表、反应场、双端契约。
- **A4（运营）**：使用后台逐关调参，依赖 UI 文案不再说谎。
- **A5（QA）**：重跑 100 关平衡基线、E2E「后台改→玩家端变」、旧战报兼容窗口验证。

---

## Requirements

**D1 · 表成为权威**
- **R1.** 玩家侧关卡读取路径改为读 `levels` 表：`GET /levels/:id` 与 `/config` 的 `levels[]` 必须返回运营落库后的值（含 `base_hp`、`name`、`difficulty`、`wave_count`、`energy_cost`、`star_targets`、`terrain_config`），以 `level_authority_test.go:18-22` 的端到端场景为验收基准，把「玩家拿到 1000」改为「玩家拿到 987654」。
- **R2.** `LoadGameConfig`（`laiyipao/server/internal/service/service.go:1601-1609`）与静态配置组装（`:1621-1623` 的 `staticConfig = sync.OnceValue(...)`）必须定义明确的读库策略与失效机制：不得继续用「进程内一次组装、永不失效」的纯静态路径下发可被运营修改的关卡；必须解决 `level_authority_test.go:33` 指出的「`LoadGameConfig` 故意不返回 error / 绝不失败」与新读库 I/O 的冲突（明确 error 语义与降级策略）。
- **R3.** 写入回执与后台文案改为生效口径：`service/adminapi.go:202-203` 与 `:295-296` 的 `PlayerAuthority`/`AppliedToPlayers` 落值、`adminviews.go:98-109` 的字段注释、`admin/src/views/LevelsView.vue:265` / `:370-373` / `:512-513` 的三处「不影响线上玩家」文案，全部由「规划记录」改为「已生效」。
- **R4.** 现状刻画测试改写为生效断言：`level_authority_test.go:54` 的 `TestLevelTableIsCurrentlyNotThePlayerSource`（原在 `:97-110` 断言玩家拿不到覆盖值）与 `:138` 的 `TestAdminUpdateLevelDeclaresNotAppliedToPlayers`（原在 `:146-150` 断言 `applied_to_players=false` / `player_authority="generator"`）必须改为新断言，并至少补一条「后台改值 → 玩家端读到改值」的 E2E。
- **R5.** 哈希与重放版本化：关卡内容变化会影响 `configVersionHash`（`service.go:1758-1764`，对 `GameConfig` 全量 JSON 取 SHA-256 前 16 位）与整局重放；必须按 `laiyipao/server/internal/service/recompute_engine.go:47-50` 的先例引入新引擎版本标识（现为 `RecomputeEngineVersionWholeBattle = "whole-battle/v2"`），历史台账保留原样，兼容窗口内不对旧 hash 放宽 enforce / I-6。

**D2 · 反应场与双端契约**
- **R6.** `burn_cloud` 火区（若 A1 拍板做）：`elements.ts:180-208` 当前 `statusDurationMs:0`、`aoeRadius:0 // [mutation] 100`（`:201`）、`spreadStacks:0`、`descr:'造成反应伤害'`，即「只有一系数较低的应伤害」（`:189-190`）；实现火区需定义持续状态实体（DoT 或地形实体，见 `docs/projects/laiyipao/04-决策记录.md:58` 第 5 问），并同步 Go 引擎镜像。
- **R7.** 明确 `corrosion_spread` 已完成、不要重做：客户端 `engine.ts:1873-1874,2000-2012`、服务端 `engine_combat.go:629-635` 已镜像传播（只写层数、不造成伤害、不触发新反应、clamp `elementCap`），canonical `reaction_specs.json:78-79` 已含半径 120 / 1 层；本单要求**修正 `elements.ts:116-117` 的过时注释**，而不是再实现一遍。
- **R8.** 双端契约保持：`laiyipao/server/testdata/reaction_specs.json` 是唯一仲裁者（`laiyipao/miniapp/src/game/reaction_contract.test.ts:11-16`），由 `reaction_contract.test.ts:43-97` 双向锁定顺序、字段、`aoeRadius`（`:74-76`）、`descr`（`:94-98`）；任何反应表改动必须「两侧同步 + `cd server && go run ./cmd/vectors` 重新导出」（`:15-16`）。

**04#4 · 逐关难度调参**
- **R9.** 把 `levels` 表建成 per-level override 载体：D1 落表后，`levelgen.go:439-452` 的 `baseHP`/`waveCount`/`difficulty`/`energyCost` 等由公式算出的值，应允许被表中逐关字段覆盖；override 缺省为空时保持现有公式与哈希不变。
- **R10.** 100 关平衡基线全量重跑：改动后重跑 `no_deadlock.test.ts:126-252`（含 `:127-134` 覆盖全部 100 关前提、`:136-143` 无死局、`:145-152` 无停滞兜底、`:230-252` 难度回归守卫）与 `difficulty.test.ts:123-262`；把 `:178` 的 3 星分布（3 星 89 / 2 星 7 / 1 星 4）、`no_deadlock.test.ts:228` 的单点墙 `[96]`、99/100 通关（`docs/projects/laiyipao/05-已知限制.md:569`）作为回归指标。
- **R11.** 文档/注释同步：更新 `docs/projects/laiyipao/04-决策记录.md:35-41,143`（D1 原推荐与批注）为新决策；更新 `elements.ts:116-117` 过时注释；更新 `docs/work/cross/research/2026-12-14-next-evolution/04-laiyipao-opportunities.md:53-61,109-117`（原条目 4/9 的「推荐 (a)」与「优先级初判」）反映本单已把 (a) 拍板。

---

## Acceptance Examples

- **AE1（覆盖 R1、R4）**：以 `level_authority_test.go:18-22` 的输入 `PUT /admin/levels/1 {"base_hp":987654,"name":"P107调参关卡"}` 写入后，`GET /levels/1` 与 `/config.levels[0]` 均返回 `base_hp=987654`、`name=P107调参关卡`；`TestLevelTableIsCurrentlyNotThePlayerSource` 由「玩家拿不到」改为「玩家拿到」后全绿。
- **AE2（覆盖 R3、R4）**：同一写入的回执 `applied_to_players=true`、`player_authority="table"`（`adminapi.go:202-203,295-296` 新值）；`LevelsView.vue:265` 提示文案不再含「不影响线上玩家」。
- **AE3（覆盖 R2）**：在运营改表后，（按 R2 选定的缓存/失效策略）玩家端在下一次配置刷新内拿到新值；`LoadGameConfig` 在库查询失败时的降级行为有明确测试（原 `:1601` 不返回 error 的约定被显式处理）。
- **AE4（覆盖 R5）**：改动上线后新对局台账记新 `engine_version`（现基线 `recompute_engine.go:50` 的 `whole-battle/v2`）；兼容窗口内旧 hash 的对局不被放宽 enforce / I-6，历史 v1 台账逐条保留。
- **AE5（覆盖 R7、R8）**：`reaction_contract.test.ts` 与 Go 侧 `laiyipao/server/internal/domain/reaction_contract_test.go` 全绿；`reaction_specs.json:78-79` 的 `spread_stacks:1 / aoe_radius:120` 与客户端 `elements.ts:245-246` 逐字一致；`elements.ts:116-117` 注释不再声称层数传播「仍不存在」。
- **AE6（覆盖 R6，若火区立项）**：`burn_cloud` 触发后产生可观测的持续状态，双端伤害逐位一致，并由 `go run ./cmd/vectors` 重新导出 canonical；若 A1 判定不做火区，则 `elements.ts:180-208` 保持「诚实文案」且 `04-决策记录.md` 记「维持现状」。
- **AE7（覆盖 R9、R10）**：任选一关写入一条 override（如 `difficulty` 调整），玩家端该关难度随之变化、其余各关不变；100 关 `no_deadlock` 与 `difficulty.test.ts` 全量重跑通过，3 星分布与单点墙 `[96]` 仍在预期内，或偏差已被显式登记为「新基线」。
- **AE8（覆盖 R11）**：`docs/projects/laiyipao/04-决策记录.md:143` 的 D1 批注由「已实施 (b)」改为「(a) 表权威（2026-12-15 决策）」；04 报告条目 4/9 的「推荐 (a)」表述更新为「已拍板」。

---

## Success Criteria

- D1：运营改关卡后，玩家端读取路径真正拿到改值；后台不再显示「不影响线上」；两个 characterization 测试改为生效断言并有 E2E 佐证。
- D2：反应表文档与实现对齐（`corrosion_spread` 标为已完成、`burn_cloud` 状态明确）；双端契约测试全绿；引擎版本化按先例落地。
- 04#4：`levels` 表具备逐关 override 能力，且缺省为空时旧哈希不变。
- 兼容性：旧战报按版本化策略处理，不静默放宽校验；100 关平衡基线全量重跑并有明确结论。
- 文档：`04-决策记录.md`、04 报告、`elements.ts` 注释三处口径一致，无残留「生成器权威」表述。

---

## Scope Boundaries

- **包含：** 玩家侧关卡读取路径与缓存/失效、回执字段与后台文案、两个测试与一条 E2E、`configVersionHash`/整局重算版本化、反应表注释与契约同步、`burn_cloud` 火区（若拍板）、逐关 override、100 关基线重跑、三处文档更新。
- **排除在外：** 技能/装备/敌人等其他内容表的权威迁移（本次只动 `levels`）；百关之外的终局/周期内容（C15）；后台关卡编辑 UI 的整体重做；限流/可观测性/CD（C18）；本单不改任何业务代码、不 commit/push/切分支。

### Deferred for later

- `burn_cloud` 火区的实体设计（DoT vs 地形）若本轮不拍板，留到下一轮决策（`docs/projects/laiyipao/04-决策记录.md:58`）。
- D5 的「按波次轮换地形」仍未做（`04-决策记录.md:147`），与本次逐关 override 不是同一机制，不搭车。
- 逐关 override 的运营后台交互（表单/校验/审计）若在 R9 只做数据层，UI 可以继续用现有编辑弹窗（`:505-514`）。

---

## 不变量变更

> D1 是「推翻既有结论」，以下逐条列出被推翻的断言/约定，每条给出 `文件:行号` + 原断言 + 替代断言。**禁止悄悄改掉**：这些是过去用测试/文案明确钉住过的事实，改动必须显式、可审查。

| # | 位置（文件:行号） | 原断言 / 约定 | 替代断言 / 约定 |
|---|---|---|---|
| I-1 | `laiyipao/server/internal/service/level_authority_test.go:54,97-110` | `TestLevelTableIsCurrentlyNotThePlayerSource`：`domain.GenerateLevel(1)` 的 `base_hp`/`name` **不等于**覆盖值（玩家走纯生成器，拿不到表值） | 玩家路径 `GET /levels/1` 与 `/config.levels[0]` 的 `base_hp`/`name` **等于**表中覆盖值；测试改名为「表已成为玩家来源」并保留纯函数**生成层**的确定性断言（`:118-125` 可保留，但需限定为「生成器本身」而非「玩家读取路径」） |
| I-2 | `laiyipao/server/internal/service/level_authority_test.go:138,146-150` | `TestAdminUpdateLevelDeclaresNotAppliedToPlayers`：回执 `applied_to_players=false`、`player_authority="generator"`（路线 b） | 回执 `applied_to_players=true`、`player_authority="table"`；测试改名并断言「生效」 |
| I-3 | `laiyipao/server/internal/service/adminapi.go:202-203` | 列表行落值 `PlayerAuthority: playerAuthorityGenerator`、`AppliedToPlayers: false` | 落值为表权威 / `true` |
| I-4 | `laiyipao/server/internal/service/adminapi.go:295-296` | 单关回读落值 `PlayerAuthority: playerAuthorityGenerator`、`AppliedToPlayers: false` | 落值为表权威 / `true` |
| I-5 | `laiyipao/server/internal/service/adminviews.go:98-109` | 字段注释「后台改的只是 `levels` 表这张规划记录」「玩家侧关卡由纯函数 `domain.GenerateLevel` 产出」 | 注释改为「`levels` 表是玩家侧权威」「写回执声明已生效」 |
| I-6 | `laiyipao/admin/src/views/LevelsView.vue:265` | 保存文案 `'已保存到规划表（不影响线上玩家）'` | 改为「已保存并生效」口径 |
| I-7 | `laiyipao/admin/src/views/LevelsView.vue:370-373` | 「本页的编辑只写 `levels` 表（规划记录），不影响线上玩家……要让改动真正生效，需要产品决策改走「表权威」路线（已知边界第 23 条）」 | 改为「本页编辑即对线上玩家生效」，删去「需要产品决策改走表权威」 |
| I-8 | `laiyipao/admin/src/views/LevelsView.vue:512-513` | 编辑弹窗 alert 标题「这些修改记录在规划表里，不影响线上玩家」、描述「后台改的值不会立刻生效——那是「已生效」与「已记录」的区别」 | 改为生效口径，删去「已生效 vs 已记录」对照 |
| I-9 | `laiyipao/server/internal/service/service.go:1601-1609,1621-1623` | `LoadGameConfig` 签名不返回 error（注释「绝不失败」，`level_authority_test.go:33` 引用）、`staticConfig` 用 `sync.OnceValue` 一次组装永不失效 | 读库后必须定义 error 语义与失效机制；「绝不失败 + 全局纯静态」不再成立（改法见 R2） |
| I-10 | `docs/projects/laiyipao/04-决策记录.md:35-41,143` | 原推荐「(b) 生成器权威 + 改文案」、批注「D1 已实施 (b)」（`:143`） | 用户拍板 (a) 表权威；推荐与批注改为 (a)，并保留原 (b) 作为历史决策留痕 |
| I-11 | `laiyipao/server/internal/service/recompute_engine.go:41-50` | `RecomputeEngineVersionWholeBattle = "whole-battle/v2"`（t41 反应溅射后的版本） | 关卡进权威后整局重算输入变化，须引入新版本号（如 v3）；v2 台账历史保留，兼容窗口内不放宽旧 hash 的 enforce / I-6 |
| I-12 | `laiyipao/miniapp/src/game/elements.ts:116-117` | 注释「`burn_cloud` 的「持续火区」仍不存在」「`corrosion_spread` 的「层数传播」仍不存在」 | `corrosion_spread` 层数传播改为「已实现（2026-10-20）」；`burn_cloud` 火区状态按 A1 拍板如实标注 |

---

## Key Decisions

- **D1 走 (a) 表权威（用户已拍板）**：推翻 `04-决策记录.md:35-41` 的 (b)。理由不再是「成本」，而是运营调参必须真正生效；原 (b) 下运营动作是死操作（`04-laiyipao-opportunities.md:112`）。
- **D2 的 `corrosion_spread` 不重做**：代码已实现（R7 证据），本单只修正文档与注释。任务描述里「把层数传播一起做」与代码现状不符，按代码如实处理——这是审计发现，不是偷工减料。
- **接受两条代价**：① 重放性断裂（关卡内容进 `configVersionHash` 与整局重放，旧 hash 对局需版本化处理）；② 100 关平衡基线全部重跑（R10）。不因为代价大就回退到 (b)。
- **逐关调参复用同一套 override**：D1 落表后，`levels` 表的字段本身就是 override（R9），不另造机制；缺省为空时保持 `levelgen.go:437` 的公式与哈希。
- **版本化而非放宽校验**：照 `recompute_engine.go:47-49` 的 t41 先例，新引擎版本记新台账，历史保留；兼容窗口内不放宽 enforce / I-6。

---

## Dependencies

- 服务端读库策略依赖 `levels` 表结构与 `AdminLevelRow`/`AdminListLevels`（`adminapi.go:209-214`）现有实现。
- 配置哈希依赖 `configVersionHash`（`service.go:1758-1764`）；整局重算依赖 `recomputeEngine`（`recompute_engine.go:73+`）与 `domain.Replay`（`game.go` 相关调用见 `service` 多处 `_test.go`）。
- 双端反应契约依赖 `go run ./cmd/vectors` 导出链（`reaction_contract.test.ts:12-16`）与 `formula_vectors.json`。
- 平衡基线依赖 `@vectors/smoke_levels.json` 夹具（`difficulty.test.ts:24`、`no_deadlock.test.ts:34`）。

## Assumptions

- 「表权威」在架构上可行：`levels` 表已含全部关卡字段（`adminviews.go:90-109` 的 `AdminLevelView` 字段），`AdminLevelWaves`（`adminapi.go:301-303`）提供波次配置。
- 玩家登录与 `/config` 下发链路能承载一次读库（或缓存）；具体缓存策略在 R2 的 planning 阶段定。
- `difficulty.test.ts:178` 的 3 星 89/7/4 与 `no_deadlock.test.ts:228` 的 `[96]` 是当前（改动前）基线，改动后需重新标定而非硬编码不变。

---

## Outstanding Questions

### Resolve Before Planning

- **[Affects R6] `burn_cloud` 火区做不做？** 任务描述把 D2 表述为「把 `corrosion_spread` 层数传播一起做」，但代码现实是层数传播已完成（`elements.ts:237-252` 等），真正未实现的是 `burn_cloud` 火区（`elements.ts:180-208`）。需 A1 明确：本轮 D2 的实际新增内容是「火区」还是「仅文档澄清 + 重跑基线 + 版本化」。`04-决策记录.md:60-68` 原推荐「先做 corrosion_spread，火区留后」，而 corrosion_spread 已做，火区正是「留后」的那条。
- **[Affects R2] `LoadGameConfig` 读库策略选哪种？** 无缓存直查 / 进程内缓存 + 失效 / 版本号协商——`04-决策记录.md:32` 第 3 问当时列出三选项但选定 (b) 后未答；本次选 (a) 必须回答。直接关系「绝不失败」约定（`level_authority_test.go:33`）如何改写。
- **[Affects R5] 版本化边界**：关卡 override 是进 `configVersionHash`（配置版本，客户端按 `?if_version=` 条件请求，`service.go:1594-1595`）还是进 `replay_hash` 前缀，或两者都进？需确定旧战报兼容窗口长度。

### Deferred to Planning

- **[Affects R9] override 字段范围**：只覆盖难度/血量，还是也含敌人配比、波次间隔（`04-laiyipao-opportunities.md:57` 原建议列了这三项）？字段越多，哈希与回归面越大。
- **[Affects R10] 回归指标阈值**：3 星分布、单点墙 `[96]`、99/100 在改动后允许多大偏差算「新基线」？需 QA 与产品共同定。
- **[Affects R11] 历史决策留痕方式**：`04-决策记录.md:143` 是把 D1 批注直接改写，还是追加一行「2026-12-15 推翻」以保留决策演进链？建议追加而非覆盖。
