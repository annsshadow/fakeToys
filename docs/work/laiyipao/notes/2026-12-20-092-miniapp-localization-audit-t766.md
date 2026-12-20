# laiyipao 玩家可见文案本地化排查（t766，只读取证）

## 一、结论（fail loud）

**未发现未本地化的玩家可见英文缺陷，零代码改动结单。**

排查覆盖了服务端错误出口、诊断/建议文案、miniapp 全部玩家可见页面（含 subPackages 通知/签到/结算/赛季/验真/图鉴）。所有落在玩家可见面上的拉丁字母串，逐条取证后都属于以下两类**刻意产品口径**，不是遗漏本地化：

1. **技术透明「依据行 / 诚实行」**：`battle_records` / `replay_hash` / `shots/hits/heat_max` / `REACTION_PAIRS` / `waveProgressHud()` / `config.reactions` / `StuckThreshold` / `score/loot/spawns` 等，均由 spec 逐字规定、并被测试逐字钉住，是「辅助诊断、权威以 replay_hash 为准」的诚实声明的一部分。
2. **全站统一的装饰性双语眉题** `section-kicker-en`（13 个页面同款），旁边就是中文主标题 `section-kicker-cn`，是视觉设计惯例。

判断口径：本仓已移除 vue-i18n（见 note 005:62），UI 文案全硬编码中文，**不存在「既有 i18n 机制」可供「按机制修」**；数据 key 的中文映射统一收敛在 `miniapp/src/utils/labels.ts` 单一出口，未知值原样返回（不吞值）。改动上述任一刻意口径都会破坏既有测试与 spec 契约，属于把「有测试钉住的产品决策」误判为缺陷，故不修。

## 二、证据链

### 1. 服务端玩家可见错误出口：全中文
- `server/internal/httpapi/httperr/httperr.go:140-202` 的 `classify` 把所有 message 归一为中文：`资源不存在` / `输入非法` / `服务内部错误` / `依赖服务暂时不可用，请稍后重试` / `分享链接已过期` / `导出任务繁忙，请稍后重试`。
- 所有业务错误常量 `errors.New` 均为中文：`auth.go:27-29`、`battle.go:26-54`、`service.go:97-104`、`share.go:22-33` 等。
- `fiberErr.Message` 是框架英文，但走 `http_error` 内部码，不作为玩家可见文案返回。
- 诊断卡片 `server/internal/domain/battle.go:953-1021` `DiagnoseFailure` 的 Title / Detail / Suggestions 全中文。

### 2. 中文映射单一出口
- `miniapp/src/utils/labels.ts`（255 行）：`currencyName` / `payloadName` / `periodName` / `REPLAY_HASH_NAME='回放哈希'` / `slotName` / `sourceName` / `windowName` / `basedOnNames` / `rewardLabel` / `qualityName` / `affixName` / `gemAttrBadge` / `gemQualityBadge`，未知值原样返回。
- 守卫测试：`labels.test.ts`、`basedOnSourceLabels.test.ts`、`slot_name_single_source.test.ts`、`replay_hash_terminology.test.ts`、`shop_payload_label.test.ts`、`equipment_search_feature.test.ts`、`gems.test.ts`、`bag.test.ts` —— 钉住「文案经同一出口、无裸英文 key 上屏」。
- 历史 note 2026-12-17-001（t206）曾把 based_on / evidence source / causal source 列为「泄漏（未修，产品口径未定）」；其后已由 `labels.ts` 的 `sourceName`/`windowName`/`basedOnNames` + `basedOnSourceLabels.test.ts` 收敛修复。

### 3. 唯一「中英紧邻」命中 = spec 逐字钉住的诚实行
严格正则 `[一-龥][a-zA-Z]{2,}|[a-zA-Z]{2,}[一-龥]` 扫全 `miniapp/src/pages/**/*.vue` 与 `subPackages/**/*.vue`：
- 只命中 `pages/battles/battles.vue:161`：`依据：数据来自全量battle_records近30天；近 30 天 battle_records 的 shots/hits/heat_max 聚合；场次以 battle_records 行数为准`。
- 该行被 `battles_r20_efficiency.test.ts:152-153` 逐字断言；`:164` 的 `辅助诊断非权威结算依据，权威请看 replay_hash` 被同文件 `:103` 逐字断言。
- spec `plans/2026-11-25-017-round20-combat-efficiency-trends-spec.md:74` 逐字规定该依据行；`round21-player-level-coach-spec.md:68` 同款逐字规定。

### 4. 其余英文标识均为「依据行/诚实行」测试钉住（节选）
- `pages/battle/battle.vue:69` `waveProgressHud()` → `battle_r27_wave_progress.contract.test.ts:117/150/249` 逐字钉住；`:108` `REACTION_PAIRS(源自引擎 lookupReaction)` → `battle_r24_element_hud.test.ts:201` 钉住；`:296` `reactionTimeline()` → `battle_r29_live_reaction_timeline.contract.test.ts:84` 钉住。
- `pages/stage/stage.vue:389` `依据：近 30 天 battle_records 的 level_id/result/wave_reached 聚合；连续失利沿用 StuckThreshold=2` → `stage_r21_coach.test.ts:135` 钉住。
- `subPackages/extra/pages/skills/skills.vue:106` `规则引擎 · 依据：battle_records…` → `skills_r23_coverage.test.ts:47` 钉住。
- 这些「诚实行」共同收口为「权威以 replay_hash 为准」，多处同时有 `replay_hash_terminology` 系列测试锁定术语。改动即为破坏契约。

### 5. 装饰性双语眉题（全站统一）
`section-kicker-en` 在 13 个页面同款出现，均为纯装饰、旁有中文主标题：`equipment.vue:6`、`login.vue:14`、`reactions.vue:6`、`me.vue:16`、`stage.vue:41`、`announcements.vue:10`、`enemies.vue:7`、`gems.vue:6`、`mastery.vue:6`、`shop.vue:29`、`skills.vue:6`、`verify.vue:20`、`signin.vue:7`。属统一视觉设计，非未本地化缺陷。

### 6. 排除面
- 纯英文 UI 按钮词正则（`>Success|Failed|Retry|Loading|Error|Cancel|Confirm|Save|…<`）全 `miniapp/src/**/*.vue` 零命中。
- `announcements.vue`（通知）正文/空态/CTA/AI 摘要全中文，仅眉题为装饰性英文。
- 管理员可见面（admin/）与日志内部文案按任务口径排除，不在本次判定范围。

## 三、判定与不修理由

- 玩家可见面上没有任何「英文技术标识直接裸奔且无中文解释」的残余；所有拉丁串要么被 label 出口映射，要么是带中文解释 + 测试钉住的刻意技术透明口径，要么是装饰性眉题。
- 本仓无 i18n 框架，任务假设的「按既有 i18n 机制修」不成立。
- 按「宁缺毋滥 / fail loud」纪律，不把有 spec + 测试钉住的产品决策当缺陷改；无代码改动、无注入反证（本轮无缺陷可造 RED→GREEN）。

## 四、门禁

- 本轮零代码改动，仅新增本 note；无 Go / 前端源码变更，故 `go build`/`go vet`/`gofmt`/`go test` 与本轮改动无关（未产生需验证的制品）。
- 文档完整性（`node scripts/check-docs-integrity.mjs`）执行结果见下。
- 未执行 git add/commit/push；未接触 `.local.keys`；未起容器（本轮无需数据库）。

## 五、范围

仅只读排查 + 新增本 note；未修改任何产品/测试代码。
