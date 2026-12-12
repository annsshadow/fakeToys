# R121-B 玩法/数据/交互反馈自由侦察报告

## §0 命题与基线
- 任务：t375（kind=work，R121 双侦察 B 路），attempt=ff04bd57-4c77-400f-ad47-3e0bb99083ca。
- 命题：从玩法数据一致性 / 交互反馈及时性 / 边界场景 / 其他四方向独立侦察，找四条件全中的立轮候选。A 路已聚焦其它维度，本轮避开。
- 基线 HEAD=`d1810c62ebddab5a070a603a8e0c528dd5149a3f`（前批 R120 已发布提交，全程未变；git status 非 ?? 项=0）。
- 四条件：①真实体验缺陷（真 Chromium 坐实非伪缺陷）②正向权威口径无反向覆盖 ③修复目标明确数行唯一锚点 ④与前序轮不同维度。全中才立候选。
- **裁定：无立轮候选，列 1 观察项 O1（HUD 距星紧凑文案被 battle.test.ts 反向权威锁定），SKIP 非 PASS**——与 R108/R112/R114/R115/R116/R117/R119/R120 观察轮同构。四条件未全中，不硬造轮次。

## §1 四条件裁定总表
| 候选 | ①真实缺陷可感知 | ②权威口径一致无反向覆盖 | ③改点唯一 | ④真浏览器可坐实 | 结论 |
|---|---|---|---|---|---|
| 玩法数据一致性（团队总目标 R36 Wiki 合成技能字段） | 否：已在 HEAD 落地无残余漂移，真浏览器坐实 9 字段呈现 | 是：权威契约钉死 | — | 是（源码+坐实合规） | 不成立 |
| 战后复盘归因 / 选卡反馈 | 否：battle.vue/feedback.ts 已落地并契约锁定，含诚实空态与建设性文案 | 是：§1F.2/§1H.2 | — | 静态+坐实 | 不成立 |
| 边界场景（极端数值 / 配置缺失） | 否：scoreTimeBudget 全防御、AI 诚实空态真浏览器坐实 | 是：§1H.3 | — | 是 | 不成立 |
| HUD 距星文案紧凑版 | 弱：措辞与设计系统建议有差，但信息可懂量纲正确 | **否：battle.test.ts 反向权威锁定（R120 已裁）** | 是（数行） | 是 | **不立轮，观察项 O1** |

## §2 四方向静态审计与权威核实
### 方向① 玩法数据一致性（团队总目标 R36，最强命题之一）
- 团队总目标 R36（Wiki 合成技能字段对齐权威 SeedSkill + 修复本地类型四字段漂移）已在 HEAD 落地，无残余漂移：
  - `laiyipao/admin/src/views/WikiView.vue:59-60` 本地类型 `composite_skills` 已补齐权威字段（id/name/element/descr/kind/base_damage/heat_cost/cooldown_ms/pierce/aoe_radius/apply_stacks/chain/unlock_level）；`:37` 导入 `@/compositeMechanicsText`。
  - `laiyipao/admin/src/compositeMechanicsText.ts:1-45` 纯显示辅助，复用 `@/skillMechanicsText`：`compositeUnlockText`(:16-19) 只认合法正整数、0/缺失/非法归 MECHANISM_EMPTY `'—'`；`buildCompositeMechanicsAi`(:33-45) 聚合『共 N 个合成技能：主动 X 个，多目标 Y 个』；诚实边界 COMPOSITE_AI_HONESTY(:26-27) 与 CTA(:30)。
  - `laiyipao/admin/src/skillMechanicsText.ts:22-45` 格式化：cooldownText 毫秒转秒、pierceText/aoeRadiusText/chainText 正整数映射、非法归 `'—'` 不输出 0/NaN/undefined。
  - `laiyipao/admin/tests/WikiCompositeMechanics.test.ts:70-101` 契约钉死：:70『ConfigResp.composite_skills 类型补齐权威字段，防四字段漂移回归』、:75-84 九列与格式化调用、:97-102 SPEC 与令牌三锚点。
  - `WikiSkillMechanics.test.ts:101-128` 技能表列名与 AI 四要素。
- 真浏览器坐实：skills 页三视口 statTexts=『基础伤害 1200 / 热量 20 / 冷却 2.5s / 穿透 2 / 溅射 120 / 连锁 3 / 需 Lv.5』等，九字段全 present（见 §4）。
- 权威口径：服务端 `laiyipao/server/internal/domain/content.go:43-56` SeedSkill snake_case json tag；`service.go:1517/:1631-1632` 下发 composite_skills。前端按权威字段消费，无漂移。裁定：合规，无候选。

### 方向② 交互反馈及时性（战后复盘归因 §1F.2 / 选卡反馈 §1H.2）
- 权威 `docs/laiyipao/design/2026-11-22-001-ai-visual-system.md:550-558`（§1F.2）：未拿满星必答『为什么没拿星』+可执行下一步；权威输入只取已存在字段（score/stars/leaked/reactions/clamped/clamp_note/replay_hash + star_targets/max_score/score_full_at_sec），不重算分数；诚实空态写清缺字段、不写『暂无数据』；三星只显示『三星达成』。
- 落地：`battle.vue:722-745 settleAttribution`（解析 clamp_note 正则 `得分超时长额度：(\d+)→(\d+)（(\d+)s 内上限`，串『实得 X 分 / 距 N 星门槛 T 还差 G / 漏怪 L / 建议』；无 clamp 不编造上限）；`:747-759 cardChoiceFeedback`；`:762-772 settleCardFeedback`；`:775-788 settleDefeatReview`。契约 `battle.test.ts:602/633` 锁定归因断言，:1370/:1395/:1416 锁定反应记录/选卡反馈/结算反馈。
- `feedback.ts:183-258 defeatReview`：缺数据诚实空态 :189-191『本局缺少失败复盘所需的波次/击杀/漏怪/反应数据，不做估算。』；cause 分支(:241-247) 漏怪多于击杀 / 反应链未触发 / 多次跳过选卡 / 防线压力；action 分支(:248-252) 给建设性建议。
- 全程跳过文案核实：§1H.2:630 要求『全程跳过仍通关是合法策略，不得羞辱玩家』；`feedback.ts:245-252` skipped>0 时给『下一局不要连续跳过选卡，优先取技能/属性卡补强构筑』，非羞辱，合规。选卡引导权威 `docs/laiyipao/GAME_DESIGN.md:170-175` 数值与 DISCARD_PER_WAVE/DISCARD_HEAT_REFUND/OVERHEAT_DURATION_MS 对齐。
- 统一响应处理：`client.ts:228` 注释一处识别一处响应，不必 28 页各套 try/catch；`:424/:450/:560/:768` 统一 timeout:20000；`:483` 统一错误文案。裁定：合规，无候选。

### 方向③ 边界场景（极端数值 / 配置缺失）
- 权威 §1H.3 `2026-11-22-001-ai-visual-system.md:632-637`：liveStarGap 与 timeBudget 共用权威数值、配置缺失隐藏写『钳分/星级配置未下发』不得显示 0 或假秒数。
- `laiyipao/miniapp/src/game/score.ts:114-148 scoreTimeBudget` 对 0/负/超大/null 全防御：waves 空→null(:119)、count/interval/delay Math.max(0,..)(:124-126)、anchorSec≤0→null(:134)、elapsedSec/remainingSec Math.max(0)(:136-137)、clamped/warning(:138-139)、文案锚点前『钳分中·距满分 Xs（即将免钳分）』绝不写保分窗口(:140-147)。
- 真浏览器坐实：stage 页合成 cfg 的 levels 为空时，AI 卡诚实空态『没有关卡曲线与星数就无法计算推进建议，请稍后重试』+ CTA『去看已解锁关卡 →』（stage-1280 亲读），正是 §1F.1 诚实空态合规表现，非缺陷。裁定：合规，无候选。

### 方向④ 其他（伪缺陷陷阱逐一核实，均为合规）
1. uni-app `<input>` 用 `password` 布尔属性掩码（非 HTML type=password），正确。
2. UNI-TEXT H5 `focus()` 不生效落 BODY，属环境限制（R112/R103/R118 已裁定）。
3. reduced-motion 全局兜底 `common.css:1109-1119` 全覆盖。
4. rank undefined 分为合成响应省略字段产物；千分位属反向权威（`rank.vue:239-243` + `levelMechanicsText.ts:47-51` + `GAME_DESIGN.md` I-7）。
5. 写操作 19 页防连点守卫齐备（R104 已判）；空态 CTA 合规 §1A.4。
6. autocomplete/inputmode/enterkeyhint 源码零命中但 uni-app H5 编译自动补齐。
7. 同值硬编码色改点不唯一；击退 knockback 裸数字双端权威锁定（admin `reactionMechanicsText.ts:28-33` + `WikiReactionMechanics.test.ts:75-76`，R115 已裁）。
8. 结算精确差额 `battle.vue:684-693 nextGoal`『还差 N 分就能拿 X 星（门槛 T 分）』已具备（§1F.1:548 不回退正向基线）。
- 裁定：无新增候选。

## §3 决定性证据：真 Chromium 三视口坐实（skills / stage × 390/768/1280）
- 环境：后端 8080 未起，用 init-script 网络层合成（占位令牌 `r121-qa-placeholder-token`，零真值）；H5 uni-app hash 路由 `#/pages/<page>/<page>`；dev server 5174；agent-browser 0.41.1，set viewport 在 open 后、reload 后 eval 快照；`--init-script` 参数（cygpath -w 原生路径）。
- 合成 cfg：version=r121-b-qa-v1，skills 两条 QA 技能（冰锥QA/焰击QA 含全部权威字段）、composite_skills 一条（冰焰融合QA 含 materialA/B/tier），levels 为空（用于触发 stage AI 诚实空态）。
- 六组合一致：`injected=1`、`isLogin=false`、`title=技能图鉴/关卡`、`cw=sw`（零横溢）、`btnTabOk=true`、`positiveTab=0`。
- skills 三视口：`bodyLen=1015`、`btnCount=7`、`hasBaseDamage/hasHeat/hasCooldown/hasPierce/hasChain/hasUnlockLv/hasComposite/hasMaterial` 全 true；statTexts 完整呈现九字段；AI 诊断卡结论+依据+CTA+诚实边界『权威以 replay_hash 为准』。
- stage 三视口：`bodyLen=321`、`btnCount=1`；AI 卡诚实空态『没有关卡曲线与星数就无法计算推进建议』+ CTA，字段探针 false 因坐实页为关卡页（非 skills 字段页），非缺陷。
- 亲读 2 张非登录页：`skills-390.png`（窄视口真实技能图鉴，九字段技能卡+AI 因果链卡+诚实边界+CTA）、`stage-1280.png`（宽视口关卡页，AI 诚实空态+四判据 CTA，居中无横溢）。

## §4 截图 SHA-256（docs/laiyipao/audits/round121-b-play/screenshots/）
| 文件 | 视口 | SHA-256 | bytes |
|---|---|---|---|
| skills-390.png | 390×844 | `3321077bb396fa071829b40cd4bf7fb391965a36804ad5693fdafdafe164f6f9` | 118950 |
| skills-768.png | 768×1024 | `e44317a11efd9247d8595504c0305f2836af1e8c5251195d2c3390ddb16ee4c8` | 198400 |
| skills-1280.png | 1280×800 | `8f72e563c28fd3df73d23fde40e925f548def56300388426afab1937b9c167d7` | 137625 |
| stage-390.png | 390×844 | `9dabf2a911a164bcf8fab41e68d8a8122ca0886361a98b503d180a332b5d0261` | 70729 |
| stage-768.png | 768×1024 | `f119bbb2704b510283b3e2dda246ffb591eb890680a2f452d29008698219e8d0` | 143341 |
| stage-1280.png | 1280×800 | `a2f7386455d56c42082dcfd95596e9fc5d9735c804b0394e6621c235fde15357` | 82465 |

## §5 观察项 O1（不立轮）
- **命题**：战斗中实时距星文案紧凑版 `battle.vue:697-707 liveStarGap` 的『距 {i+1} 星 {target-score}』（:704）缺『还差/分/门槛』字样，与 §1F.3:562 建议文案『距 {i+1} 星还差 {gap} 分（门槛 {t} 分）』有措辞差。
- **不立原因**：`battle.test.ts:594/598/1462` 反向权威明确锁定紧凑文案『距 1 星 1941』『距 2 星 4916』；信息可懂、量纲正确、无体验投诉，属措辞偏好非缺陷。R120-B 侦察报告 `docs/laiyipao/recon/ROUND120_B_RECON.md:22-28` 已裁定同源观察项。若未来产品要求逐字对齐设计系统文案，需先消除契约锁定并统一改点，再另行立轮。
- 钳分口径 §1H.3 统一：`liveStarGap`（levelStarTargets）与 `timeBudget`（scoreTimeBudget）均取自服务端权威自洽，`settleAttribution`（battle.vue:722-745）同样用 levelStarTargets + clamp_note 解析，无漂移。

## §6 与既有轮次不重复论证
- R120-B 聚焦 HUD 距星文案（本轮 O1 同源，继承不重复立轮）；R119-B 聚焦击退单位；R112/R118 聚焦对比弹层 dialog 闭环；R115 聚焦登录错误态红框；R120-A 聚焦筛选 chip 键盘四件套。
- 本轮对团队总目标 R36 落地状态、战后复盘归因/选卡反馈、边界极端值防御做独立复核，四方向均判不成立或同源观察项，无与 R98-R120 重叠的新候选。

## §7 诚实边界
1. 后端 8080 未启动，全部响应由 init-script 合成（占位令牌 `r121-qa-placeholder-token`），非真实服务端数据；合成 0/2 解锁、AI 空态均为边界夹具，不做真实玩法结论。
2. 合成 cfg 的 levels 为空导致 stage 页 AI 诚实空态，为夹具产物而非缺陷；真实关卡数据下 AI 卡呈现结论+依据+CTA（R120 stage 坐实已覆盖）。
3. 三视口坐实的是 skills/stage 两页；battle.vue 归因/选卡反馈 HUD 文案为静态源码审计 + 契约断言核实，未在战斗中真浏览器渲染该文案。
4. stage 页字段探针（hasBaseDamage 等）为 false 是坐实页选择所致（这些字段属 skills 页），不能据此推断技能字段缺失。
5. 改前 recon（本命题）未重做 A/B 对照；裁定基于既有契约断言与设计系统原文。
6. 本轮为侦察轮，裁定 SKIP 非 PASS；不产出任何业务代码变更。

## §8 Hygiene
- HEAD `d1810c62...` 全程未变；`git status --porcelain` 非 `??` 项 = 0（tracked 零改动）。
- `git diff --check` RC=0。
- 源码零 `--r121-` 令牌残留（ops_grep laiyipao/miniapp/src 命中 0）。
- 产出目录无 `.env`/`.pem`/`.key`/`.local.keys` 真值文件；令牌与注入标记为占位符，零真实域名/IP/密钥。
- 证据 6 张截图均存在且 UNIQUE；自启 dev server job 与 driver job 收尾前全部回收。