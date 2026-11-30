# R40 并行侦察报告：Wiki 剩余 config 键与 admin 真实缺口备料

本报告为只读侦察，目的是为下一轮 R40 选定真实、可验证的缺口，延续 R31–R39 的「权威字段对齐」系列。未改业务源码、未创建实现、未运行构建、未执行 git、未发布。严守零真值：示例值全部取自公开 /api/v1/config 的游戏数值，路径均为仓库相对路径，不含密钥/口令/真实域名/IP/个人路径。

## 0. 侦察范围与方法

- 工具：ops_grep / ops_read_files / read / grep（只读），证据均给出 文件:行号。
- 权威锚点：Go server/internal/domain 与 server/internal/service；admin src/api/types.gen.ts；公开 config 快照 docs/laiyipao/audits/round38-wiki-recipes/data/config.json。
- 排除已展示字段：levels/enemies/skills/composite_skills/recipes/equipment/gems/gem_qualities/mastery_families/reactions/skins/drop_rates/score_rules/skill_rules（其中 skins/drop_rates 已有 tests/WikiSkinDropMechanics.test.ts 守卫，score_rules/skill_rules 见 WikiView.vue:1237-1281）。
- 排除历史争议：装备元素标签协同（miniapp bag_upgrade.test.ts:122-140 守卫文案不承诺）、burn_cloud 火区（改 replay_hash 需用户授权）——均不触碰。
- 判定优先序：权威字段已下发 + 双端真实消费 + Wiki/文档无展示或展示不实。

## 1. 候选缺口 A（推荐）：rating_weights 五维权重——Wiki 裸英文 key + 本地类型漂移 + 测试夹具用旧键名

### 1.1 权威类型与种子值

- Go 权威结构 domain.RatingWeights：server/internal/domain/power.go:253-259，五个 snake_case 字段 element_coverage / reaction_coverage / mastery_done / equipment_synergy / mechanic_depth。注释 246-251 明确：json tag 缺失会退化成 PascalCase 且客户端静默拿到 undefined。
- 种子值 DefaultRatingWeights()：power.go:262-269 → 12 / 15 / 10 / 12 / 8。
- 序列化载体 ContentResp.rating_weights：server/internal/service/adminviews.go:172、service/adminapi.go:425；版本哈希覆盖见 service/config_verify_test.go:194。
- admin 权威类型 RatingWeights：admin/src/api/types.gen.ts:566-572，五字段与 Go 逐字一致；挂在 GameConfig 的 types.gen.ts:476。
- 公开 config 实测快照：docs/laiyipao/audits/round38-wiki-recipes/data/config.json 的 rating_weights 段为上述五键与 12/15/10/12/8，与种子一致。

### 1.2 双端消费证据（最充分的一项）

- 服务端：power.go:350-354 ComputeBuildRating 用五个权重加权求和得到 BuildRating.Total；power_gaps_test.go:59-71 钉住契合度/元素覆盖口径。
- miniapp 页面：src/pages/index/index.vue:470-528 dims 按权重算五维份额（权重和=0 诚实回退 0）；:534-550 ratingGrade 用「各维上界×权重」做加权满分分母（默认 525）；:565-574 marginalGain 按权重×缺口排序；_shared/r12GrowthPriority.ts:6,50、skills/gems/equipment/bag 四页（如 skills.vue:299）均消费。
- miniapp 权威类型：src/api/client.ts:144 rating_weights；夹具 src/test/fixtures.ts:147、index/index.test.ts:200-206 用正确五键。

### 1.3 Wiki 当前缺口（三合一，均真实）

- 展示不实：admin/src/views/WikiView.vue:933-937 评分表 Object.entries(cfg?.rating_weights ?? {}).map(([k, v]) => ({ k, v }))，维度列直接渲染裸 key（element_coverage 等英文），权重列渲染原始数字；无中文标签、无单位/口径说明，读者无法把 equipment_synergy 与游戏里的「装备契合」对应起来。
- 本地类型漂移：WikiView.vue:77 本地 ConfigResp.rating_weights 为 Record<string, number>——权威是封闭五字段结构，这里退化成任意字符串键，任何错别字键都能进且不报错，与 R36 修复 composite_skills 四字段漂移属同一类。
- 测试夹具漂移且守卫失真：admin/tests/WikiView.test.ts:69 夹具用 damage/survival/element/economy/tempo 五个与权威完全不符的旧键名；断言 :157-164 只检查 damage/30/tempo，于是测试全绿却把错误键钉成正确展示。线上实际下发的是 element_coverage 等五键，两者对不上。
- 文档只写用途不写键名：docs/laiyipao/system/08-contracts.md:350「构筑评分五维权重」、05-api-reference.md:254「五维权重」均未列权威键名与中文对照。

### 1.4 建议契约口径

- 新建纯函数 helper（如 admin/src/ratingMechanicsText.ts，沿用 R31–R38 的 MECHANISM_EMPTY 同源复用约定），提供五个权威 key → 中文标签的确定性映射（element_coverage→元素覆盖、reaction_coverage→反应链、mastery_done→专精投入、equipment_synergy→装备契合、mechanic_depth→机制深度）与未知 key 的逐字兜底（如「（未知维度#key）」，不猜测、不吞字段）。
- 展示表按权威五键固定行序渲染，未下发的键显示 MECHANISM_EMPTY，断言中文标签与权重数值同源；权重为原始整数，不换算百分比。
- 本地类型 ConfigResp.rating_weights 由 Record<string, number> 收紧为与 types.gen.ts:566-572 一致的五字段结构。
- 契约测试真实 import 该 helper（不内嵌实现），覆盖五键映射、未知键兜底、空/缺失；同步修正 WikiView.test.ts:69 夹具为权威五键并把断言改为中文标签。
- AI 四要素（结论/依据/honesty/hash 安全 CTA）与三视口横滚沿用 R34–R38 既有口径；依据标注「公开 /api/v1/config rating_weights，与服务端 DefaultRatingWeights 同源」。

### 1.5 风险与禁改面

- 风险低：五键集合稳定（种子+快照+双端夹具三处一致），无引擎/结算耦合；唯一需注意是未知键兜底不得静默丢弃（否则又变回展示不全无人知）。
- 禁改：server/internal/domain/power.go 的权重算法与 json tag、engine/replay/hash/score/settle/loot、tokens.css、以及历史争议（装备元素标签协同、burn_cloud/replay_hash）。只在 admin WikiView.vue + 新 helper + 测试 + SPEC/报告 范围动。

## 2. 候选缺口 B：chapters 章节元数据——Wiki 仅作下拉选项，四个元数据零展示

### 2.1 权威类型与种子值

- Go 权威结构 domain.Chapter：server/internal/domain/levelgen.go:22-35（含 StartLevel/EndLevel/TerrainKind/BossEnemyID 及生成用 BaseHP/Waves/EnemyIDs/MaxElement/ArmorPermille）。
- 下发载体 service.ChapterInfo：server/internal/service/service.go:1554-1562，六字段 id/name/start_level/end_level/terrain_kind/boss_enemy_id；:1651 由 c.TerrainKind/c.BossEnemyID 填充。
- admin 权威类型 ChapterInfo：admin/src/api/types.gen.ts:435-442；miniapp src/api/client.ts:124-127 一致。
- 种子值 levelgen.go:40-75 共 6 章；公开快照 config.json 的 chapters 段实测：1 边境哨站 1–20 oil_drum/boss0；2 工业废墟 21–40 collapse_wall/boss0；3 冻原 41–60 charge_tower/boss16；4 感染矿井 61–80 tidal_gate/boss0；5 母巢外围 81–95 rotor_vane/boss19；6 母巢核心 96–100 charge_tower/boss22。

### 2.2 双端消费证据

- 服务端引擎真实消费：levelgen.go:326,337 TerrainKind 决定关卡地形；:442,565 BossEnemyID 决定 BOSS 波次；:84-86 ChapterOf 按关卡映射章节。
- miniapp 消费（偏弱，仅 id/name/start_level）：src/pages/index/index.vue:553-563 章节里程碑用 start_level；src/pages/stage/stage.vue:439,553-560 章节星级总览；:8,89 展示章节名。
- 注意：end_level / terrain_kind / boss_enemy_id 在 miniapp 业务代码中除类型定义（client.ts:124-127）、夹具（test/fixtures.ts:134-135）、单测夹具（stage_detail_race.test.ts:29-31）外无业务消费——真实消费集中在服务端引擎。

### 2.3 Wiki 当前缺口

- WikiView.vue:1344-1348 关卡 tab 只把 cfg?.chapters 渲染成 el-select 下拉选项（label=name / value=id），start_level/end_level/terrain_kind/boss_enemy_id 四个元数据完全不展示。
- 本地类型 WikiView.vue:76 已列六字段（未漂移），缺口在展示而非类型。
- 复用障碍：admin/src/levelMechanicsText.ts:16-20 的 TERRAIN_LABELS 仅映射 oil_drum/collapse_wall/charge_tower 三类，缺 tidal_gate/rotor_vane（公开 config 第 4/5 章正在用）；若新增章节表直接复用 terrainText 会把这两章译成英文裸 kind。
- 夹具伪值：WikiView.test.ts:66-67 章节地形写 plain/cave，非真实五类地形；docs/laiyipao/system/08-contracts.md:351 明写 chapters 6 章参数（含 terrain_kind / boss_enemy_id），Wiki 却无展示——文档声明与文档站不一致。

### 2.4 建议契约口径

- helper 扩展 chapterTerrainText / chapterBossText：地形映射补全五类（油桶/塌墙/蓄能塔/潮闸/旋翼，术语以引擎语义为准并标注配置基值），boss_enemy_id>0 显示敌人名或 #id，0 显示 MECHANISM_EMPTY；关卡区间按 start_level–end_level 展示。
- 固定 6 章行序契约对账（公开快照 6 章×4 元数据 = 24 格零不符），AI 聚合「共 N 章、含 BOSS 章 M、地形种类 K」。
- 本地类型保持与 types.gen.ts:435-442 同源；测试夹具换成真实五类地形值。

### 2.5 风险与禁改面

- 风险中：① 客户端半消费（end_level/terrain_kind/boss_enemy_id 业务零消费），双端真实消费只服务端硬消费，弱于候选 A；② terrainText 中文映射不全，需补两章且不能改 engine 的地形 key；③ BOSS 敌人名需从 enemies 表按 id 取，跨表口径要写清。
- 禁改：同候选 A（engine/replay/hash/score/settle/loot/tokens），另 terrain key 本身、levelgen 生成参数不得改；只做展示/口径层。

## 3. 不推荐项：server_time（易变字段，非展示缺口）

- 权威：service.go:1544 ServerTime time.Time，每请求 time.Now()；types.gen.ts:480 / client.ts:181 类型为 string。
- 真实消费：miniapp 时钟校准 store/game.ts:445,460（200 用响应体 serverTimeMs 优先，304 回退 server_time）；服务端缓存用它在字节处切分 service.go:1671,1675。
- 不推荐理由：它是被 config_verify_test.go:123-138 显式从版本哈希里排除的易变字段，每请求都变。文档站展示服务器当前时间既无玩法意义，又会破坏 R31–R39 建立的 config 快照 sha256 逐视口对账可复现性。判定为已下发+已消费但不应进 Wiki 展示，不作为 R40 候选。

## 4. 范围 2：其它 admin 视图字段漂移核查

- ContentView.vue:1-160：读公告/兑换码/审计/对账各自 API（fetchAnnouncements/fetchRedeemCodes/fetchReconcile 等），不直接消费公开 config 或双端引擎字段；AI 走 buildLocalRecommendation（:48-50）。未发现与公开 config 的字段漂移。
- RecomputesView.vue:1-80：读重算审计 API（fetchRecomputes/fetchRecomputeStats），engineStatus 只读服务端给的 summary.engine.status（:65-71），注释明确判据在后端、不在前端另写一套。未发现字段漂移。
- AiInsightCard.vue:1-56 / adminAiInsight.ts：通用展示组件，只消费 AiInsight 结构，不碰 config 键。未发现字段漂移。
- 结论：其它视图无权威已下发 + 双端消费 + 展示不实的真实缺口；本轮唯一实在的漂移集中在 WikiView 自身（候选 A 的本地类型 + 测试夹具 + 裸 key 展示）。

## 5. 一句话推荐

推荐候选 A（rating_weights 五维权重对齐）作为 R40：权威五键与种子值（12/15/10/12/8）三处一致、服务端 ComputeBuildRating 与 miniapp 四处页面双端真实消费、而 Wiki 恰好同时存在本地类型漂移与测试夹具旧键名失真（测试全绿却展示错键），是 R31–R39「权威已下发+双端消费+展示不实」最典型且禁改面最干净的三合一缺口；chapters（候选 B）留作备选，server_time 不推荐。
