# 来一炮（laiyipao）· 下一步最值得进化什么

- 日期：2026-12-14
- 性质：只读代码审计（未跑全量测试、未构建），证据全部来自仓库源码/文档/测试注释
- 范围：`laiyipao/`（Go/Fiber 服务端、uni-app H5、Vue 管理端、PostgreSQL），并对照 `docs/projects/laiyipao/` 与 `docs/work/` 的既有计划
- 口径修正：任务描述里的「50 张表」实际是 **31 个 goose 迁移、55 张表**（`laiyipao/server/migrations/00001_core.sql` … `00031_reaction_timeline.sql`）；玩家端 **125 条路由**（Get 73 / Post 38 / Put 10 / Delete 4），后台另有 56 条
- 规模实测：服务端 586 个 Go 文件 / 119,515 行；H5 端 332 个 ts/vue / 72,928 行；管理端 46 个 ts/vue / 13,173 行

## 证据等级

| 级别 | 含义 |
|---|---|
| 实读 | 我直接读了源码/测试/配置并引用行号 |
| 文档 | 仓库文档的自述（`docs/projects/laiyipao/`），未逐条复核 |
| 推断 | 由结构推出、没有实测（文中标明） |

---

## 一、玩法与内容

**现状总评**：玩法骨架完整（100 关 / 800 波 / 6 章 / 21 敌 / 42 技能 / 18 装备 / 8 宝石 / 96 专精节点），确定性战斗是真正的工程强项（20Hz 定点、FNV1a64 哈希、双端向量、全 100 关可完成性守卫）。真正的短板不在“做得对不对”，而在“内容生命周期”：主线是一次性的，元素与地形这些创新点的深度还没被完全兑现，新手到首胜之间也没有真正的教学。

### 1. 战斗中断即蒸发体力：开局凭证只活在页面内存里

- **证据**：`laiyipao/miniapp/src/pages/battle/battle.vue:1307`（每次进战斗页都 `await api.startBattle(levelId.value)`）；同文件 `:823`、`:844`、`:990`（本地只持久化倍速与帮助已读，凭证不落盘）；`laiyipao/server/internal/service/battleabandon.go:27`（未结算 token 留在库里直到过期）、`:45-47`（放弃时才标 used 并退体力）；`laiyipao/server/internal/httpapi/battle_token_recovery_test.go:21`、`:62`（“重取会再扣一次体力”是 R151 已知代价）。
- **现状与问题**：`StartBattle` 在同一事务里扣体力并插入 `battle_tokens`。玩家刷新页面、误触返回、微信/浏览器杀进程之后，token 丢失而体力已扣；30 分钟 TTL 内旧 token 还在库里，但没有任何读入口。H5 没有后台推送，刷新是高频动作，这是最容易被感知的“不公平”。
- **建议动作**：三选一或组合：(a) 客户端把 `token_id / level_id / seed / issued_at / build 快照` 写入 storage，进战斗页先尝试恢复；(b) 最小版本——`onUnload` 未结算时二次确认并调 `/battle/abandon`；(c) 服务端支持“同关同构筑复用未过期 token”，或提供 `GET /battle/current`。
- **预期收益**：直接减少体力损失（每局净成本 1~6 点），减少客服/补发，提升“敢点返回”的信任感。
- **成本与风险**：恢复要处理构筑漂移（期间换装备/升技能会让哈希不同）；复用 token 会让“反复开局不结算”的写放大更便宜，需保留现有身份限流；服务端要保证一个玩家最多一个未结算 token。
- **与现有计划是否重叠**：开放价值清单 B2「破坏性操作重入保护」只覆盖了部分操作（R156–R158 已落地），不含凭证恢复；05 已知限制未登记此点。
- **优先级初判**：A

### 2. 100 关之后没有“下一步”：终局与周期性内容缺位

- **证据**：`laiyipao/miniapp/src/pages.json`（19 个页面，无每日挑战/活动/邮件页）；`laiyipao/server/internal/seeder/seed.go:319`（任务固定 12 条）、`:374`（商城固定条目）；`laiyipao/server/internal/service/progression.go:167`（`user_daily_challenges` 只是防线挑战次数计数，不是每日玩法）；`docs/projects/laiyipao/05-已知限制.md` 第 30 条（无邮件/补偿系统）；`laiyipao/server/internal/service/stats.go:276-281`（看板只有平均最高关、平均战力、通关 100 关人数）。
- **现状与问题**：主线打通后只剩排行榜、防线挑战/被挑战、专精树；没有每日/每周玩法、赛季、活动、邮件、回归奖励。内容消耗速度远快于产出速度，而现有系统都没有“每天都回来”的理由。
- **建议动作**：最小闭环优先：每日挑战（固定种子一关 + 全服榜 + 首胜奖）、周常（防线挑战/元素限定关）、邮件/补偿箱（运营发奖 + 战报异常自动补偿）。第二步再做赛季化（专精/装备分支、皮肤收集进度）。
- **预期收益**：直接作用于 D1/D7/D30 与回访频次；让排行榜与防线系统有真实用户。
- **成本与风险**：新表（daily_challenge_defs/runs、mail）、新页面、新 API；赛季重置会动进度数据，需迁移与回滚方案；长期内容产能是持续成本。
- **与现有计划是否重叠**：不重叠。现有 round 计划集中在可访问性与 UI 打磨；开放价值清单 B/C 批次也没有此项。
- **优先级初判**：A（在 1、3 之后）

### 3. 元素反应仍有“空壳”：burn_cloud 的持续火区

- **证据**：`laiyipao/miniapp/src/game/elements.ts:116`（“burn_cloud 的持续火区仍不存在”）、`:180-189`（burn_cloud 规格只有系数与状态时长）；`docs/projects/laiyipao/05-已知限制.md` 第 19 条。
- **现状与问题**：7 条反应里 6 条有真实效果，burn_cloud 只有“较低系数的应伤害”。元素反应是 I-1 的核心卖点，最强的火系反应却没有区域/持续效果，构筑深度打折。
- **建议动作**：引擎里补火区实体（每 tick 定点伤害、半径、持续时间），同时升 replay hash 版本（沿用 v1→v2 的兼容窗口做法，见 `laiyipao/server/internal/service/recompute_engine.go:47-49`）；Go/TS 双端同步并重导 vectors。
- **预期收益**：火系从“数值”变成“控制/区域”，与地形、卡牌选择产生组合空间。
- **成本与风险**：改伤害口径与哈希锚点 → 历史战报不可重放；必须双版本兼容并重跑 100 关平衡。开放价值清单 C1 已判定“会破坏回放哈希 + 需重跑平衡”，属需外部事实的类别。
- **与现有计划是否重叠**：与 C1 同一件事（那里判“先别做”）。我的区别是：先做内容版本化（见条目 9/11 的版本议题），再做它。
- **优先级初判**：B

### 4. 逐关难度调参缺位：一套缩放 + 一堵 L96 墙

- **证据**：`laiyipao/server/internal/domain/levelgen.go:439-455`（baseHP、波数、难度、能量全部由 chapter + progress 推出，没有逐关参数）；`laiyipao/miniapp/src/game/no_deadlock.test.ts:178`（L96 是护甲门，不是攻击门）；`docs/projects/laiyipao/05-已知限制.md` 第 6 条（99/100 通关，L96 是刻意墙）。
- **现状与问题**：难度是公式产物，能过/不能过由全局缩放决定；已经出现过“3 星白送 → 改 StarTargetRatio”（`laiyipao/miniapp/src/game/difficulty.test.ts:169`）与 L96 墙两次修正。没有逐关旋钮，运营也调不了（见条目 9）。
- **建议动作**：生成器加可选的 per-level override（难度系数、敌人配比、波次间隔），默认全空以保持哈希不变；用 balance.probe 的全 100 关数据自动标记“过易/过难”关并输出建议表；把 3 星分布（现 89/7/4）当回归指标。
- **预期收益**：难度曲线可控，回归风险变小，给内容运营一个安全旋钮。
- **成本与风险**：override 一旦参与生成就必须进 replay 前缀/哈希，否则旧战报错位；需测试防静默漂移。
- **与现有计划是否重叠**：05 第 6 条只是登记现状；不重叠。
- **优先级初判**：B

### 5. 新手只有一张引导卡，没有“第一局”

- **证据**：`laiyipao/miniapp/src/pages/index/index.vue:53-58`（first-run-guide 卡片）；`laiyipao/miniapp/src/pages.json`（无 tutorial 页）。
- **现状与问题**：新玩家第一次交互是首页卡片 → 直接进正常战斗。战斗页信息密度很高（暂停/倍速/图例/手牌/元素 HUD），没有分步教学、没有“必过”的首局、没有失败兜底。
- **建议动作**：做一关专用 tutorial（固定种子与手牌，分步提示：选卡 → 触发反应 → 热度过热），完成后给首胜奖励；复用现有引擎，不进正常关卡表与排行榜。
- **预期收益**：首日流失通常发生在第一局；这条直接作用于 activation。
- **成本与风险**：新遮罩/文案/页面；tutorial 战报不得进榜单，需要白名单或专用模式位。
- **与现有计划是否重叠**：不重叠。
- **优先级初判**：B

### 6. 地形：每关最多一种，组合玩法没被用上

- **证据**：`laiyipao/server/internal/domain/levelgen.go:321`（chapterTerrainFor 单种类判定）；`docs/projects/laiyipao/05-已知限制.md` 第 15 条（terrain_used ≤ 2 kinds）。
- **现状与问题**：I-4 设计了 5 种地形，但每关只出一种；oil_drum 实测 33% 生效率（第 7 条称刻意，但“放 6 个只有 2 个有效”仍是体验问题）。
- **建议动作**：允许每关 1–2 种地形组合，挑 5–10 关做“地形关”难度峰值；重新标定 oil_drum 的触发半径/条件。
- **预期收益**：关卡差异度与可感知策略维度提升。
- **成本与风险**：地形组成进生成器 → 进哈希；需重跑 no_deadlock 与平衡。
- **与现有计划是否重叠**：05 第 15 条登记了上限；不重叠。
- **优先级初判**：B

---

## 二、服务端

**现状总评**：分层干净（cmd → httpapi → service → domain），并发/幂等/所有权/错误分类都有结构性守卫，防作弊链条相当完整（S 段比对 + 整局 Go 引擎重算 + 熔断 + 台账）。短板在“运维面”与“发布面”：单实例假设、指标默认关闭且无告警、内容发布到不了玩家、部署靠手工。

### 7. 单实例假设：限流、熔断、看板缓存全在进程内

- **证据**：`laiyipao/server/internal/httpapi/middleware.go:876-879`（进程内计数，多副本 = N × 额度）、`:989-991`（全局限流同理）；`laiyipao/server/internal/service/recompute_gate.go`（熔断状态在 Service 内存）；`docs/projects/laiyipao/07-系统架构.md`（明确写“当前不支持水平扩展”）。
- **现状与问题**：一台机器一个进程；要扩容或滚动发布，限流会放大 N 倍、熔断各实例独立、TTL 缓存一致性下降。运维手册给了 `RATE_LIMIT_SCALE=1/N` 的临时办法，但那是压测/多实例的补丁而不是方案。
- **建议动作**：抽一个 Limiter/Counter 接口（内存实现 + Redis 实现），灰度顺序先限流、后熔断状态；或者先做容量结论（单实例能撑多少 DAU）并写进 SLO，明确何时必须换。
- **预期收益**：解除扩容阻塞；滚动发布不再需要停服。
- **成本与风险**：Redis 是新依赖与新故障域；限流键/窗口语义要与现有测试对齐；无 Redis 时需降级。
- **与现有计划是否重叠**：06/07 文档登记了现状；开放价值清单 B4 只涉及 SLO/日志，不涉及共享限流。
- **优先级初判**：B（触发条件：DAU 上千或需要滚动发布）

### 8. 可观测性“有工具、默认关、无告警”

- **证据**：`laiyipao/server/internal/httpapi/metrics.go:25-83`（手写 Prometheus 指标：结算分段、连接池、身份×状态段），`laiyipao/server/internal/httpapi/routes.go:74-78`（仅 `METRICS_ENABLED=true` 时注册）；`METRICS_ENABLED` 默认 false（见 `docs/projects/laiyipao/06-运维手册.md`）；仓库内无 Grafana/Alertmanager 配置；访问日志是 `log.Printf` 纯文本（`laiyipao/server/internal/httpapi/middleware.go:292-331`）。
- **现状与问题**：计费/结算/池指标都有，却默认不暴露；没有告警规则、没有看板、没有结构化日志。出问题时只能 SSH 上机看。
- **建议动作**：生产默认打开 `/metrics`（仅内网监听），补一套最小告警（结算 p95、5xx 率、池耗尽、重算不符率、备份失败），日志改 JSON 并保留 trace_id。
- **预期收益**：事故发现从“玩家反馈”变成“分钟级告警”，也为 SLO 提供数据。
- **成本与风险**：要部署 Prometheus/Grafana 或托管服务；指标是进程内口径，多实例需 sum；打开端点有信息暴露面（内网限制）。
- **与现有计划是否重叠**：开放价值清单 B4（SLO/slow log/trace）部分重叠；增量是“告警与看板”。
- **优先级初判**：B（准备正式上线时抬到 A）

### 9. 内容发布管线：后台改关卡对玩家不生效

- **证据**：`laiyipao/server/internal/service/level_authority_test.go:12-24`（现状刻画：运营调参对玩家完全不生效，界面也看不出来）、`:128-138`（产品决策走 (b)：生成器继续权威，回执声明 `applied_to_players:false`）；`laiyipao/server/internal/seeder/seed.go:251`（关卡由生成器播种）。
- **现状与问题**：后台有完整的关卡 CRUD/波次编辑/重新生成，但玩家读的是代码里的生成器。运营动作是死操作，只是被明确标注了。
  > **2026-12-20 复核追加（R11/t685）：上述证据与现状描述是 2026-12-14 审计时的历史快照，已被 2026-12-15 的 (a) 决策取代。** `level_authority_test.go:12-24` 现行是 `TestLevelTableIsPlayerSource`（断言玩家读 `levels` 表），`:55-68` 是 `TestAdminUpdateLevelDeclaresAppliedToPlayers`（断言 `applied_to_players=true` / `player_authority="table"`）；原「运营调参对玩家不生效 / 走 (b) / `applied_to_players:false`」均已不成立。现行代码口径见 `laiyipao/server/internal/service/level_authority.go:18-32,57-89,349-382`，决策留痕见 `docs/projects/laiyipao/04-决策记录.md:44-49,150`。原文保留为历史快照，不删历史。
- **建议动作**：产品层面二选一并落地：(a) 让生成器读 DB 的 per-level override（推荐，与条目 4 同一机制）；(b) 砍掉后台关卡编辑 UI，只留只读。无论哪条，补一条“改了之后玩家端真的变了”的 E2E。
  **（2026-12-15 已拍板并实施 (a)：D1 表权威，玩家侧开战/结算/回放/诊断均读 levels / level_waves。）**
- **预期收益**：消除“运营以为改了”的静默失效；为线上调平衡留入口。
- **成本与风险**：(a) 动哈希锚点，必须版本化；(b) 会让运营失去现有能力。
- **与现有计划是否重叠**：05 第 23 条与 level_authority_test 已登记（“需要产品决策”）。本条目是把它推到决策，不是发现。
- **优先级初判**：A（作为决策项，不一定是大工程）

### 10. API 契约没有统一出口：只有后台 TS 类型生成

- **证据**：`laiyipao/server/internal/apitypes/apitypes.go:3-14`（注册表只覆盖后台响应类型）；`laiyipao/server/cmd/tygen`（生成 TS）；玩家端 125 条路由没有 OpenAPI/代码生成；`docs/projects/laiyipao/11-API参考.md` 是手写 markdown。
- **现状与问题**：玩家端契约靠 Go 类型 + 手写 TS 类型 + 契约测试维持；第三方、客户端、测试工具拿不到机器可读的 API 描述。
- **建议动作**：以路由表 + 请求/响应类型生成 OpenAPI 3（先覆盖玩家端核心 30 条），CI 校验文档与代码一致。
- **预期收益**：减少字段漂移（03 工程约束第 4 条的痛点）；可生成 SDK；便于做 API 兼容性检查。
- **成本与风险**：Fiber 没有声明式 schema，需要给 handler 加注解或注册表；一次投入中等。
- **与现有计划是否重叠**：不重叠（tygen 是后台专用）。
- **优先级初判**：C

### 11. 结算热路径跑整局引擎重算，缺延迟预算与压测

- **证据**：`laiyipao/server/internal/service/game.go:437`（每局结算都调 `recomputeEngine`），`laiyipao/server/internal/service/recompute_engine.go:73-165`（重跑 + 比对 + 熔断 + 台账），`laiyipao/server/internal/httpapi/metrics.go:35-43`（结算分段指标已暴露）。
- **现状与问题**：防作弊很强，但每个结算都跑一遍 Go 引擎；单实例 + 单 PG 下没有压测基线，也没有结算 SLO（`cmd/loadtest` 被排除出覆盖率，CI 不执行）。
- **建议动作**：用真实输入重放 1000 局，建立 p50/p95/p99 基线并写 SLO；压测时用 `RATE_LIMIT_SCALE` 放大；若成为瓶颈，再考虑只对高分/可疑局整局重算（现有熔断与台账已具备分级基础）。
- **预期收益**：上线前知道容量上限，避免“防作弊把自己拖垮”。
- **成本与风险**：要造可重复的压测夹具；分级重算会降低防作弊覆盖面。
- **与现有计划是否重叠**：前端 perf_baseline 只覆盖引擎 tick，服务端没有基线；不重叠。
- **优先级初判**：B

### 12. 迁移的可逆性与零停机纪律仍有缺口

- **证据**：`laiyipao/server/migrations/`（31 个迁移，部分 Down 有损：00011/00013/00014/00015/00016，见 `docs/projects/laiyipao/13-部署指南.md`）；`docs/projects/laiyipao/06-运维手册.md`（生产单独跑 migrate；`MIGRATIONS_ON_BOOT=false`；00013 被登记为 expand-contract 违规）。
- **现状与问题**：迁移总体纪律很好（扩缩分离、回滚演练、兼容矩阵），但仍存在不可逆迁移与“回滚只能靠代码回滚、DB 向前”的现实。对一个小团队够用，但对“发布即迁移”的自动化是阻塞。
- **建议动作**：给不可逆迁移加“向前修复”模板与回滚 runbook 测试；把 `cmd/migrate` 的 dry-run/计划输出纳入发布流水线；在测试环境做一次真实 Down 演练。
- **预期收益**：为条目 21 的 CD 铺路，降低发布事故。
- **成本与风险**：写不可逆迁移的补偿脚本成本高；演练需要可用测试库。
- **与现有计划是否重叠**：13/06 文档已有清单；本条目是把“清单”变成“演练”。
- **优先级初判**：C

---

## 三、前端

**现状总评**：工程化程度高（类型门禁 + 注入错误验证、覆盖率门禁、体积预算、0 警告构建、59 个契约测试），Canvas 渲染做过真正的优化（离屏图层、draw-call 预算 120），admin 的按需引入把首屏从 1981 KB 降到 1101 KB。短板是“验证只到 jsdom”：没有真机、没有浏览器 E2E，同时几个巨型文件已到维护临界点。

### 13. 真机兼容与性能没有基线

- **证据**：`laiyipao/miniapp/vitest.config.ts`（环境 node，`src/**/*.test.ts`）；`docs/projects/laiyipao/05-已知限制.md` 第 30 条（无真机 FPS 实测）、第 4 条（像素级视觉未在真机验证）；`laiyipao/miniapp/src/game/perf_baseline.test.ts:20`（引擎 4.0 µs/tick 有基线，渲染没有）。
- **现状与问题**：渲染层优化很多（`laiyipao/miniapp/src/render/canvas.ts:143-149`、`:875`），但没有任何设备上的帧率/内存/首屏时间基线。H5 要面对 iOS Safari、低端 Android、微信内置浏览器。
- **建议动作**：建设备矩阵（小屏 iPhone、低端 Android、桌面 Chrome），测首屏、战斗 FPS、内存三项；用 Playwright 或云真机做自动化回归；合成证据与真机证据分开标注（项目已有此纪律）。
- **预期收益**：避免“桌面流畅、低端机卡顿”，也是发布前必须的证据。
- **成本与风险**：需要设备/云真机；H5 FPS 噪声大，要用分位数 + 固定场景。
- **与现有计划是否重叠**：开放价值清单 C3（真机视觉验收）部分重叠；本条目增加了性能基线。
- **优先级初判**：A

### 14. 巨型单文件已到维护临界点

- **证据**：`laiyipao/miniapp/src/pages/battle/battle.vue`（114 KB / 2916 行）、`laiyipao/miniapp/src/render/canvas.ts`（108 KB）、`laiyipao/miniapp/src/game/engine.ts`（121 KB）、`laiyipao/miniapp/src/pages/me/me.vue`（78 KB）、`laiyipao/miniapp/src/pages/bag/bag.vue`（67 KB）、`laiyipao/miniapp/src/api/client.ts`（54 KB）；服务端 `laiyipao/server/internal/httpapi/routes.go`（60 KB）、`middleware.go`（44 KB）。
- **现状与问题**：大文件本身不是罪，但这些文件同时承担 UI、状态、协议、渲染、生命周期，任何修改都要跨上下文阅读；测试又按页拆，定位困难。好消息是 59 个契约测试在保护行为，重构窗口不错。
- **建议动作**：只做低风险切分：battle.vue 抽 composables（战斗循环/结算/暂停），canvas.ts 按图层拆（背景/实体/HUD），client.ts 按 API 域拆。不动逻辑，靠现有测试兜底。
- **预期收益**：降低修改成本与回归风险，缩短新人上手时间。
- **成本与风险**：大 diff、merge 冲突；纯移动也可能破坏响应式/闭包；必须一文件一 PR 且测试全绿。
- **与现有计划是否重叠**：R60–R124 都是功能/可访问性，没有结构性重构；不重叠。
- **优先级初判**：B

### 15. 依赖面没有按“只交付 H5”裁剪

- **证据**：`laiyipao/miniapp/package.json:24`（uni-h5）与 `:33`（uni-mp-weixin）及其余 19 个 `@dcloudio` 包；同文件 `:8` 只有 `build:h5`。
- **现状与问题**：2026-11-14 已确认只交付 H5，但 21 个 `@dcloudio` 包（含 mp-*、quickapp、harmony）仍在 dependencies。它们不进 H5 产物（体积有闸门），但扩大安装时间、审计面与升级噪音；pnpm audit 基线也挂在这条构建链上。
- **建议动作**：逐包删除未使用平台包，每删一个跑一次 H5 构建 + 体积闸门 + 测试。
- **预期收益**：更小的供应链面、更快的 CI 安装、更少的升级冲突。
- **成本与风险**：uni-app 包之间可能有隐式依赖，删错会在构建期报错；必须一次一包。
- **与现有计划是否重叠**：平台范围调整只删了构建脚本与 manifest 段，没有清依赖；不重叠。
- **优先级初判**：C

### 16. 可访问性：键盘之外没有证据

- **证据**：`laiyipao/miniapp/src/styles/*.contract.test.ts`（59 个契约测试，R60–R124 主要覆盖键盘/焦点/触控目标）、`r101SemanticA11y.contract.test.ts`（语义有部分覆盖）；无 axe、读屏或对比度自动审计。
- **现状与问题**：近 60 轮把键盘可达性做到了很高水准，但屏幕阅读器（ARIA name/role/live region）、颜色对比度、`prefers-reduced-motion` 没有系统性证据。
- **建议动作**：引入 axe-core 到 vitest（或 Playwright），加一份人工读屏清单（VoiceOver/TalkBack）；把 reduced-motion 接进 canvas 动画。
- **预期收益**：从“能 Tab 到”变成“能理解并使用”。
- **成本与风险**：axe 会一次性报出大量历史问题，需要分批基线；读屏测试成本高。
- **与现有计划是否重叠**：与 R60–R124 的 a11y 主题同向，但不重复（那些是键盘契约）。
- **优先级初判**：B

---

## 四、质量

**现状总评**：这是全仓最强的部分之一：契约测试、变异测试、所有权扫描、只读守卫、错误分类守卫、文档漂移守卫、覆盖率反漂移三道守卫、CI 里“门禁必须真的会红”的自检。需要补的不是“更多测试”，而是“口径回补”和“验证层次”：覆盖率 ratchet 被临时下调后没有回补；双引擎缺差分模糊；端到端只到 API，不到浏览器。

### 17. 覆盖率 ratchet 临时下调后没有回补

- **证据**：`laiyipao/miniapp/vitest.config.ts:92-96`（89/82/84/90；同处注释记录实测曾是 94.35/89.95/93.32/95.26）；`laiyipao/admin/vitest.config.ts:79-83`（79/78/84/82；注释记录曾 92.48/86.59/91.20/94.28）。
- **现状与问题**：2026-11-01 为恢复 CI 绿临时下调，注释明写“补测后必须逐步拉回（ratchet 只许升不许降）”。一个半月后仍是下调值，等于 ratchet 失效、新增未测代码被放行。
- **建议动作**：先补 me.vue / client.ts / admin 新视图的用例，再把阈值逐档调回（每次 +2pt），每档用 CI 实测确认。
- **预期收益**：恢复门禁意义；顺带补齐最易出问题的页面分支。
- **成本与风险**：写测试是纯成本；覆盖率不等于正确性（项目自己也知道），但它防倒退的底线。
- **与现有计划是否重叠**：不重叠。
- **优先级初判**：A（低成本、高确定性）

### 18. 双引擎（TS/Go）缺差分模糊测试

- **证据**：`laiyipao/miniapp/src/game/`（13 个引擎文件）与 `laiyipao/server/internal/domain/engine*.go`（Go 镜像，见 `docs/projects/laiyipao/08-服务端.md`）；`laiyipao/server/testdata/engine_pure_vectors.json`（19.9 MB 固定向量）；全仓 Go 测试无 `func Fuzz`（grep 无命中）。
- **现状与问题**：两个实现靠固定向量对齐，而不是随机输入下的差分。任何一侧改了分支，只要向量没覆盖就可能漂移；后果是结算误判（enforce 下拒发）或漏判。
- **建议动作**：Go 侧加差分 fuzz：生成合法 BattleConfig/输入，分别跑 Go 引擎与 TS 引擎（node 子进程或预导出的 TS 输出），断言 hash/事件序列一致；最小失败样例沉淀进 testdata。
- **预期收益**：把“固定向量”升级为“输入空间验证”，这是双实现唯一可信的长期护栏。
- **成本与风险**：TS 引擎在 Node 里跑需要 vitest/tsx 环境；fuzz 吞吐受双端启动限制；要定义“合法输入”生成器。
- **与现有计划是否重叠**：`formula_vectors` / `engine_pure_vectors` 是静态契约；不重叠。
- **优先级初判**：A（防作弊正确性）/ 实施上可先 B

### 19. 浏览器端到端缺位

- **证据**：`laiyipao/scripts/e2e.ps1`（19 步，API 级）；`laiyipao/miniapp/vitest.config.ts`（node/jsdom）；`.github/workflows/laiyipao-ci.yml:215-295`（miniapp job 只有类型/单测/构建，无浏览器步骤）。
- **现状与问题**：后端有真库 e2e，前端只有 jsdom 单测；真实 H5 路由、Canvas、localStorage、手势、页面生命周期（onHide/onShow/onUnload）没有自动化验收。项目历史上多次吃到“假绿”的亏。
- **建议动作**：用 Playwright 跑 3 条冒烟：游客进首页 → 打第 1 关 → 结算；刷新中断 → 体力行为；配置条件请求 → 304。CI 里 `build:h5` + 静态 serve 后执行。
- **预期收益**：抓住“单测全绿但页面是白的”这一类问题。
- **成本与风险**：CI 时间与浏览器依赖；Canvas 断言需要像素/截图基线，先从 DOM/网络断言开始。
- **与现有计划是否重叠**：B1（弱网）已落地，C3（真机视觉）不同；不重叠。
- **优先级初判**：A

### 20. “100 关零死锁”是真守卫，但只覆盖一种维度

- **证据**：`laiyipao/miniapp/src/game/no_deadlock.test.ts:127`（前提检查：夹具确实覆盖全部 100 关）、`:158`（阈值按新口径标定，最低 0.2975 在第 34 关）、`:223`（满配 7 seed 全胜）；`laiyipao/miniapp/src/game/engine.test.ts:641`（MAX_BATTLE_TICKS 是防挂死最后防线，历史上第 22/33/34 关掩体死锁）；`docs/projects/laiyipao/05-已知限制.md` 第 6 条（默认构筑 99/100，L96 刻意墙）。
- **现状与问题**：这个守卫是真的（全 100 关、真引擎、真关卡数据、有前提检查与多种子），不是采样或恒真断言。但它的判据是“在默认/满配构筑下能打完”，不覆盖：低配/非默认构筑、不同帧率/平台、渲染层、服务端 Go 引擎。它也不能替代真机。
- **建议动作**：把“构筑矩阵”（默认/低配/元素限定/满配）+“Go 引擎同关同 seed”纳入同一守卫；对 L96 这类刻意墙单独断言“只有护甲能翻盘”，防止它悄悄变成普通关或彻底不可过。
- **预期收益**：守卫从“一维可完成性”变成“多构筑 × 双引擎”。
- **成本与风险**：100 关 × 多构筑会显著变慢（现在全扫 2.3–3.7s/遍，7 seed 已是数倍）；需要抽样 + 每章最少关数的策略（文件注释里已有此原则）。
- **与现有计划是否重叠**：不重叠。
- **优先级初判**：B

---

## 五、运营

**现状总评**：CI 是真正的多门禁流水线（含“门禁必须会红”的自检、依赖漏洞闸门、进程存活检查），部署文档与运维手册非常完整。缺口在“上线之后”：没有 CD、没有产品埋点、没有告警，长期分析数据还会被 prune 掉。

### 21. 没有客户端埋点：留存/漏斗只能靠战报反推

- **证据**：`laiyipao/miniapp/src` 全目录 grep 无 analytics/track 调用；`laiyipao/server/internal/service/stats.go:333-368`（DAU 由 battle_records 推导）；`laiyipao/server/cmd/prune/main.go:70-72`（battle_records 超保留期可删）；`docs/projects/laiyipao/05-已知限制.md` 第 30 条。
- **现状与问题**：看板有 DAU、关卡漏斗、反应分布，但全部来自战报：只看得到“打了的人”，看不到进首页没打、卡在选卡、进商城没买、次日没回。且战报 30 天后会被 prune，长期趋势无从计算。
- **建议动作**：最小事件表 + 客户端批量上报（page_view、battle_start、battle_end、shop_view、purchase、signin、error），保留 90 天并做每日汇总后再删明细；先只埋 10 个事件，接进现有看板。隐私上只用匿名 id，不采设备指纹。
- **预期收益**：这是所有留存/新手/平衡决策的前提；没有它，后面的内容投入只能靠猜。
- **成本与风险**：新表与上报端点、批量与离线补发、事件膨胀；必须明确“不采 PII”，并遵守仓库的 secrets 纪律。
- **与现有计划是否重叠**：B4 只是服务端分桶/SLO，不含产品埋点；不重叠。
- **优先级初判**：S（后续一切的前置）

### 22. 部署没有 CD：手工 scp/ssh

- **证据**：`laiyipao/deploy/README.md:45-60`（编译 → scp → systemctl 的手工步骤）；`.github/workflows/laiyipao-ci.yml`（只有 CI，无 deploy job）。
- **现状与问题**：每次发布靠人照 README 操作，容易漏迁移、nginx、回滚。项目已是三端（server/admin/h5）+ systemd + nginx。
- **建议动作**：加手动触发的 GitHub Actions deploy（`workflow_dispatch` + environment 保护 + Secrets）：构建三端 → 上传 → SSH 执行 migrate/restart → 健康检查 → 失败自动回滚上一版。先只做测试环境。
- **预期收益**：发布可重复、可回滚、有记录。
- **成本与风险**：需要服务器凭据（走 Secrets）；部署脚本本身要测试；先手动触发降低风险。
- **与现有计划是否重叠**：不重叠。
- **优先级初判**：B（有测试环境后可升 A）

### 23. 数据保留：战报 30 天后删除，经济流水永不删

- **证据**：`laiyipao/server/cmd/prune/main.go:67-78`（三张表白名单与保留理由）、`:28-42`（wallet_flows 不删，只归档到 wallet_flows_archive）。
- **现状与问题**：分析数据被删（战报），审计流水只增不减（归档到冷表仍是同库膨胀）。备份/恢复时间会随流水线性增长。
- **建议动作**：prune 之前先做每日汇总表（关卡/留存/经济），让明细可删；wallet_flows 冷表分离或按年分区。
- **预期收益**：分析不丢、库不膨胀、恢复可预期。
- **成本与风险**：汇总口径要与现有看板一致（否则出现两套数）；分区是 DDL，需要停机窗口或在线迁移。
- **与现有计划是否重叠**：06 运维手册登记了保留策略；不重叠。
- **优先级初判**：B

---

## Top 5 推荐

1. **#21 客户端埋点与数据闭环（S）**：它是 #2、#5、#13 和后续一切内容投入的判据。没有漏斗与留存，任何“进化”都只能靠感觉；而且战报 30 天就被 prune，越晚做越缺历史。
2. **#2 终局与周期性内容（A）**：主线 100 关是一次性内容，现有循环不足以让人每天回来。先做每日挑战 + 周常 + 邮件，是最小成本的留存闭环。
3. **#1 战斗中断续玩（A）**：刷新/误触返回就蒸发体力，是最直接的“不公平感”，修复成本可控（先做 abandon-on-unload，再做 token 恢复）。
4. **#13 真机 + 浏览器验证基线（A，与 #19 一起做）**：Canvas 渲染优化很多，却没有设备上的证据；jsdom 全绿不能证明页面可用。先做 Playwright 冒烟，再做设备矩阵。
5. **#17 覆盖率 ratchet 回补（A）**：一个半月前承诺“补测后拉回”，现在仍在下调值。低成本、确定性强，且能顺带补齐 me.vue/client.ts 这些最容易出问题的分支。

备选（若目标是“上线运营”而非“产品进化”）：#8 可观测性告警 与 #22 CD 应提前到 Top 5。

## 三个“看着诱人但别做”的方向

1. **让装备等级/星级生效。** 已实测否决（`docs/projects/laiyipao/05-已知限制.md` 第 10 条）：攻击预算已超上限（装备 1080 vs 上限 1000），护甲只买到 +0.68% 血量；根因是 21 个敌人里 14 个攻击为 0、两只小怪漏怪占 82% 伤害。做了只会破坏平衡，而 UI 上 `Level/Star` 字段（`laiyipao/server/internal/service/equipment.go:100-107`）看起来“应该有用”。更值得做的是把这两个字段从界面/响应里诚实收敛，而不是给它们补效果。
2. **让后台改关卡直接对玩家生效（作为顺手修复）。** `laiyipao/server/internal/service/level_authority_test.go:12-24` 已刻画：玩家走纯生成器，后台改表不生效。直接改成“表权威”会同时推翻 replay 前缀、100 关平衡与 Go/TS 双端生成一致性。可以做，但必须是产品决策 + 版本化（见 #4/#9），不能当顺手改动。
   > **2026-12-20 复核追加（R11/t685）：本条「玩家走纯生成器、后台改表不生效」是 2026-12-14 历史状态；此方向已于 2026-12-15 按本条建议的「产品决策 + 版本化」路径实施 (a) 表权威（`laiyipao/server/internal/service/level_authority.go:18-32`、`docs/projects/laiyipao/04-决策记录.md:44-49`），并非当顺手修复改动。** 原文保留为历史快照。
3. **在没有内容版本化之前实现 burn_cloud 火区。** 它要改伤害口径与 replay hash（`laiyipao/miniapp/src/game/elements.ts:116`；`docs/work/cross/ops/2026-11-16-001-open-value-backlog.md` C1），一次性让所有历史战报不可重放，并需要重跑 100 关平衡。先做“内容版本化 + 双版本兼容窗口”，再实现它。

---

## 补充核验与深化（attempt 5）

> 本节为 attempt 5 的独立复核，不改上文任何结论。方法：对原文的关键数字/论断做确定性计数与源码抽查，再对 Top 1 的「客户端埋点闭环」给出可执行设计。未跑全量测试、未改代码。

### A. 关键论断抽查（10 条，10 pass / 0 fail）

| # | 原文论断 | 核验方法 | 结果 |
|---|---|---|---|
| 1 | 31 个 goose 迁移 / 55 张表 | `Get-ChildItem laiyipao/server/migrations/*.sql` 计数 31；对全部 SQL 取 `CREATE\s+TABLE` 匹配 55 | **pass**（31 / 55） |
| 2 | 125 玩家路由（Get 73 / Post 38 / Put 10 / Delete 4） | 对 `laiyipao/server/internal/httpapi/routes.go` 逐动词统计 `.Get(`/`.Post(`/`.Put(`/`.Delete(`/`.Patch(` | **pass**（73/38/10/4/0，合计 125） |
| 3 | 服务端 586 Go 文件 / 119,515 行 | `Get-ChildItem -Recurse *.go`（排除 vendor/testdata）逐文件 `Measure-Object -Line` 求和 | **pass**（586 / 119515） |
| 4 | H5 332 ts/vue 文件 / 72,928 行 | `laiyipao/miniapp/src` 递归取 `.ts`/`.vue` 逐文件计行 | **pass**（332 / 72928） |
| 5 | 战斗中断即蒸发体力、重取会再扣一次 | `laiyipao/server/internal/httpapi/battle_token_recovery_test.go:11-21`、`:27-84` 明确记录“重取=再扣一次体力”是有意保留的已知代价；`laiyipao/miniapp/src/pages/battle/battle.vue:1307` 每次进战斗页都 `startBattle()` | **pass** |
| 6 | 限流全进程内（多副本=N×额度） | `laiyipao/server/internal/httpapi/middleware.go:876-879`（`perIPLimiter` 注释“进程内计数…多副本=N×副本数”）、`:1025-1043`（`globalLimiter` 单桶）；`config.go:583` `RateLimitScale=envFloat("RATE_LIMIT_SCALE",1.0)` 是全局缩放补丁 | **pass** |
| 7 | 结算热路径整局重算、无压测基线 | `laiyipao/server/internal/service/game.go:233` `SettleBattle`、`:437` 调 `recomputeEngine`；`laiyipao/server/cmd/loadtest/main.go:4-12` 确有最小压测器，但只测单 URL、非 CI 步骤，仓库无结算延迟 SLO | **pass**（原文“cmd/loadtest 被排除、CI 不执行”属实；工具存在不等于有基线） |
| 8 | 覆盖率 ratchet 被下调未回补 | `laiyipao/miniapp/vitest.config.ts:88-97` 注释“2026-11-01 临时下调…补测后必须逐步拉回”，现值 89/82/84/90；`laiyipao/admin/vitest.config.ts:75-84` 同款注释，现值 79/78/84/82 | **pass** |
| 9 | 无 `func Fuzz` | 全仓 `grep "func Fuzz"` 零命中（Go 测试仅固定向量） | **pass** |
| 10 | 无客户端埋点 | `laiyipao/miniapp/src` 全目录（含 `*.ts`/`*.vue`）grep `analytics|trackEvent|.track(|sendBeacon|dataLayer|gtag|mixpanel|umeng` 零命中；`um.*` 全部是测试里的 uni mock；看板 DAU 由 `laiyipao/server/internal/service/stats.go:333-368` 从 `battle_records` 反推 | **pass** |

补充边界：`laiyipao/server/cmd/prune/main.go:68-81` 的删除白名单只有 battle_records / replay_verifications / admin_audit_logs，`wallet_flows` 明确不删；与原文第 23 条一致。另：`stats.go:284-331` 反应分布已改为读增量汇总表 `dashboard_reaction_counts`（00025 迁移触发器累加），说明“先汇总再删明细”在本仓已有可复用范式，下面埋点设计沿用同一思路。

### B. 深挖 Top 1：客户端埋点闭环（可执行设计）

#### B1. 最小事件表（先只埋 10 个，宁缺毋滥）

| 事件名 | 触发点（H5 文件级） | 关键属性（均为低基数、无 PII） | 回答的问题 |
|---|---|---|---|
| `app_open` | `laiyipao/miniapp/src/App.vue:5-8` `onLaunch` + 每次 `onShow` | `session_id`、`config_version`（`client.ts:76` 的 `version`） | DAU / 会话数 / 冷启动分布 |
| `page_view` | 统一在路由层：`laiyipao/miniapp/src/pages.json` 的 19 页，用 `onShow` 生命周期注入 | `page`（枚举路径，非 URL query） | 首页→选关→战斗→背包的漏斗 |
| `battle_start` | `laiyipao/miniapp/src/pages/battle/battle.vue:1307` `startBattle()` 成功后 | `level_id`、`token_id`、`seed` 前 8 位、`build_hash` | 开局转化、关卡热度 |
| `battle_end` | 同文件结算完成分支（`:1469` 起 `settleInput` / `:1484` 重取路径之后） | `token_id`、`level_id`、`result`（win/lose/abandon）、`duration_ms`、`reactions_used` 计数 | 关卡通过率、单局时长、弃局率 |
| `battle_abandon` | 同文件 `:1618-1635` `abandonBattle()` | `token_id`、`reason`（unload / 手动） | 量化第 1 条「刷新蒸发体力」的真实规模 |
| `energy_block` | `laiyipao/miniapp/src/pages/stage/stage.vue` 体力不足拦截处（"体力不足" toast） | `level_id` | 体力墙卡点 |
| `shop_view` / `purchase` | 商店页 `pages/shop/shop.vue`（`purchase` 挂购买成功回调） | `item_id`、`result`（success/insufficient） | 商城漏斗、经济健康度 |
| `signin` | `pages/signin/signin.vue` 领取成功回调 | `day_index` | 签到留存钩子 |
| `error` | `laiyipao/miniapp/src/api/client.ts:407-491` `request()` 的 `fail`/`ApiError` 出口（401 分支 `:435-477` 单独打点） | `error_code`（枚举）、`path`（模板化，去 query）、`http_status` | 网络失败率、401 风暴 |

**明确不采**：设备指纹、精确位置、`guest_token`/`Authorization`（`client.ts:185-203` 的凭证键绝不进事件）、昵称原文、完整 `replay_hash`。`user_id` 用服务端从令牌解析出的值，客户端不传身份。

#### B2. H5 上报层：一个模块，两个钩子

- 新增 `laiyipao/miniapp/src/telemetry/index.ts`，导出 `track(event, props)` 与 `flush()`。内部做：事件白名单校验 → 属性基数裁剪 → 本地环形队列（最多 200 条，复用 `uni.setStorageSync` 持久化，键名 `lyp_events_q`，与 `client.ts:185` 的 `lyp_` 命名空间一致）→ 满 20 条或距上次 flush > 30s 或 `onHide` 时批量 POST。
- **唯一网络出口复用** `laiyipao/miniapp/src/api/client.ts:407` 的 `request()`：`track()` 不自己发 `uni.request`，这样令牌刷新（`:434-477`）、HTTPS 强校验（`:34-61`）与"一个网络出口"纪律不被绕过。埋点请求**失败静默**（不能影响游戏），但要进 `error` 自身计数做自监控。
- 接入点只有两处：① `App.vue:5` 的 `onLaunch`/`onShow` 装 `page_view` 与 `session_id`；② 上表各业务回调里加一行 `track(...)`。`battle.vue` 的 `onUnload`（`:1672`）/`onHide`（`:1772`）里 `flush()`，顺带解决第 1 条的中断观测。
- 离线补发：队列落 storage，下次 `app_open` 先 flush 再拉配置；事件带客户端生成 `event_id`（`crypto.randomUUID()` 或时间戳+计数器）供服务端去重。

#### B3. 上报到哪：新路由，复用现有鉴权与限流族

- 新增 `POST /api/v1/events/batch`，挂在 `laiyipao/server/internal/httpapi/routes.go:81` 的 `v1` 组下、走 `requireUser(s.Svc)`（游客与账号都已有令牌，`client.ts:276-279` 的 `getToken/getGuestToken` 可直接用），body 为 `{ events: [...] }`，单批上限 50 条、属性白名单由服务端二次裁剪（不信任客户端）。
- 中间件照抄 `routes.go:92-108` / `:310-312` 的组合：`authRateLimit("events", eventsPerUserLimit)`（按 `user_id`，见 `middleware.go:1045-1058`）+ `globalLimiter("events", globalEventsLimit)`（见 `:1025-1043`）。建议值：每用户 60 批/分钟（正常一局最多触发 3 批），全局按预估 DAU×2 设定。
- Service 层新增 `IngestEvents(ctx, userID, events)`：按 `event_id` 做 `ON CONFLICT DO NOTHING` 去重 → 批插 `client_events` 明细表 → 同一事务更新 `client_events_daily` 汇总计数器（沿用 `dashboard_reaction_counts` 触发器/事务累加的既有范式，`stats.go:284-296`）。返回 `202 Accepted`，客户端据此清队列。
- 看板复用 `routes.go:339` 的 admin 组：加 `GET /admin/events/overview`，服务端读**汇总表**而非明细，避免 DAU 查询重蹈 `stats.go:333-347` 的 1M 行/JIT 覆辙。

#### B4. 与 battle_records 30 天 prune 解耦（关键设计约束）

- **独立表、独立保留期**：`client_events` 原始明细保留 90 天，`client_events_daily` 汇总保留 13 个月。两者都**不进** `laiyipao/server/cmd/prune/main.go:68-81` 的现有三表白名单——在白名单里新增独立条目并注明"埋点明细，90 天；汇总不删"，与 `battle_records`（30 天，含 replay CASCADE）彻底分离。这样即便战报被删，DAU/留存/漏斗仍可算。
- **汇总先行**：每日 cron（或随 prune 一起）把 `client_events`  older-than-90d 的数据聚进 `client_events_daily(day, event, page/level/user_bucket, count, dau_bitmap_hint)` 后再删明细，正是 `stats.go:284-331` 已验证的"写入时累加、读时只查小表"路子。注意 DAU 需要去重：`client_events_daily` 存每日 distinct `user_id` 计数即可满足 DAU；D1/D7 留存需要 cohort 级中间表 `event_cohorts(first_day, d1, d7, d30)`，在汇总任务里按 `min(occurred_at)` 回填一次，之后只增量更新。
- **重复数据可接受**：`battle_start`/`battle_end` 与 `battle_records` 有重叠，但前者服务于"没结算成功的局"与漏斗，后者服务于验真/经济，口径不同不互相替代；不去重跨表。

#### B5. DAU / 留存 / 漏斗口径（写进代码注释与看板 tooltip）

- 时区统一 `Asia/Shanghai`（与 `stats.go:362-367` 的 DAU 口径一致，避免两套数）。
- **DAU** = 当日有任意事件的 distinct `user_id`（首选 `app_open`，无 `app_open` 时降级为任意事件）；WAU/MAU 为 7/30 滚动窗口 distinct。
- **D1/D7/D30 留存** = 以用户**首次** `app_open` 所在日 D 为 cohort，D+n 日有任意事件的用户数 / cohort 人数；分母只取 D 日有 `app_open` 的用户，排除测试号（沿用后台现有 user_id 白名单机制）。
- **新手漏斗**（按同一 session/day 去重）：`app_open` → `page_view:stage` → `battle_start(level=1)` → `battle_end(result=win, level=1)` → 次日 `app_open`。每一步分母为上一步人数，分子为到达人数。
- **战斗漏斗**：`battle_start` → `battle_end`，通过率按 `level_id` 分桶；`battle_abandon` 单列，直接量化第 1 条问题的规模。

#### B6. 多副本下的限流与安全

- 现状 `perIPLimiter`/`authRateLimit`/`globalLimiter` 都是进程内（`middleware.go:874-879`、`:1025-1058`），多副本按 N 倍放大。埋点是高频写端点，最容易被刷，分三阶段：
  1. **单实例期**：直接用现有中间件 + `RATE_LIMIT_SCALE=1/N`（`config.go:583`）应急；复用现有 per-user + global 双层。
  2. **上副本前**：给埋点端点单独做**DB 配额**——按 `user_id` 在 `client_events_quota(user_id, day, count)` 上计数，超限直接 202 丢弃但不入库（不依赖进程内存，天然多副本一致）。这是最小成本、和现有"写放大按身份限"思路（`middleware.go:902-923`）一脉相承的方案。
  3. **长期**：若上 Redis，把 Limiter 抽成接口（对应原文第 7 条），埋点作为第一个共享计数器试点。
- 防滥用额外约束：单批 ≤50 条、`event_id` 去重、属性白名单、服务端强制覆盖 `user_id`（忽略客户端传入身份）、不返回任何业务数据（只 202）。

#### B7. 预计工作量（人日，1 人推进）

| 工作项 | 估算 |
|---|---|
| 迁移：`client_events` / `client_events_daily` / `event_cohorts` / `quota` + 索引 | 0.5 |
| Go：`POST /events/batch` + `IngestEvents` + admin overview + 单测/契约测试 | 1.5 |
| H5：telemetry 模块 + 10 个埋点接入 + 离线队列 + 单测 | 1.5 |
| 汇总任务（rollup/cohort/prune 集成）+ 口径测试 | 1.0 |
| 看板最小视图 + 文档（口径说明、隐私声明） | 1.0 |
| 浏览器冒烟（配合原文第 19 条 Playwright） | 0.5 |
| **合计** | **≈6 人日（区间 5–8）** |

前置依赖：应与第 19 条（Playwright 冒烟）同期做，用浏览器测试验证 `page_view`/`onHide` flush 真发生；否则埋点本身也可能"假绿"。隐私合规按仓库 secrets 纪律（`AGENTS.md`），事件表只存匿名 `user_id` 与枚举属性，不采 PII。
