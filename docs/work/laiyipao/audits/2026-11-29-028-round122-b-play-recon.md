# R122-B 玩法 / 数据 / 交互反馈自由侦察报告

## 0. 结论

裁定：**立轮候选 1 项** —— R120「筛选/切换 chip 键盘四件套」实施存在系统性范围遗漏：6 组带选中态 + @click 的可点 chip 未被 R120 16 组契约（r120FilterChipKeyboard.contract.test.ts:28-45）或 R100 契约（r100ClickableView.contract.test.ts:26-35）覆盖。真 Chromium 三视口坐实键盘不可达。四条件全中。

- 观察轮 R108/R114/R116/R117/R119/R120-B/R121-B 均为无候选；本轮坐实**真实、可修、未覆盖**的缺口，不属于观察轮。
- 与 R120 不是重复立轮：这 6 组是 R120 清单之外的独立控件（不同页面 / handler / class），属 R120 实施的范围遗漏（scoping miss），不是对已修控件的返工。队长授权「勿因与前轮同类自我设限」。

## 1. 命题

筛选/切换 chip 是 toggle button 语义的一等交互控件。R120 已为 10 页 16 组补齐四件套（role=button + tabindex=0 + @keydown.enter 同 handler + :aria-pressed 同值），但全量扫描发现另有 6 组同类控件被 R120 16 组清单和 R120_A 侦察「10 页 51 处」清单同时遗漏，仍是裸 view/text：无 role、无 tabindex（Tab 序列永不命中）、Enter 不改选中态、读屏无法获知选中项。

## 2. 四方向裁定

| 方向 | 结论 | 依据 |
|---|---|---|
| 核心战斗闭环 | 合规（无候选） | battle.vue:722-745 settleAttribution / :747-759 cardChoiceFeedback / :762-772 settleCardFeedback / :775-788 settleDefeatReview；feedback.ts:183-258 defeatReview 缺数据诚实空态（:189-191）/ 建设性归因（:241-247）/ 非羞辱行动（:248-252）；client.ts:228 一处识别一处响应 |
| 玩法深度（图鉴/构筑/养成） | **发现缺口（立轮）** | 6 组筛选/切换 chip 键盘不可达：bag 技能图鉴元素筛选、me 我的页签、reactions 贡献视图切换、stage 章节切换、announcements 公告时间筛选 |
| 反馈及时性与可撤性 | 合规（无候选） | battle.vue:1614-1644 abandon 前置守卫 + 二次确认（放弃退体力/无战报奖励）+ abandoning 防双击；shop.vue:406-414 购买二次确认；me.vue:1284-1308 退出登录二次确认；bag 预设 apply/delete/wash 共享在途守卫 |
| 边界/极端值 | 合规（无候选） | score.ts:114-148 scoreTimeBudget 全防御（waves 空→null:119 / Math.max(0):124-126 / anchorSec≤0→null:134 / 锚点前不写保分窗口:140-147）；client.ts:739-800 config 版本哈希+304 零字节+server_time 校准；token expires_at 主动续期（client.test.ts:249-292） |

其余伪缺陷候选逐项核实为合规（非缺陷）：uni-app H5 自动补 autocomplete/inputmode/enterkeyhint/type=password；UNI-TEXT focus() 落 BODY 属环境限制；reduced-motion 全局兜底 common.css:1109-1119；rank undefined 分合成响应省略字段；千分位反向权威 rank.vue:239-243；写操作 19 页 busy 守卫齐备；空态 CTA 合规 §1A.4；同值令牌硬编码零像素变化改点不唯一；击退 knockback 双端权威锁定；aria-current 双端源码零命中（非本轮候选）。stage-390 截图「地形变化 undefined」为合成 cfg 缺机制字段产物，非前端缺陷（诚实边界）。

## 3. 四条件逐条判定

| 条件 | 判定 | 证据 |
|---|---|---|
| ① 真实缺陷坐实 | **PASS** | 真 Chromium 5 页×3 视口=15 组合：me/bag/reactions/announcements 全部 role=null、tabIndex=-1、ariaPressed=null、Enter changed=false；stage role=button/tabIndex=0（R100 已补）但 ariaPressed=null |
| ② 权威唯一无反向权威 | **PASS** | 2026-11-22-001-ai-visual-system.md:209-214 §1B.2.5 FilterBar + :230 §1B.3 焦点环键盘可达 + :926 WCAG 2.4.7；R120 SPEC.md:13 明确「缺 :aria-pressed 读屏用户无法获知当前筛选选中项」、:18 队长裁定四件套必须纳入 aria-pressed、:47 不变量禁静态 true/false；反向权威（禁用态/遮罩/在途态）均不适用启用态筛选 chip |
| ③ 改点唯一 | **PASS** | 5 个文件 6 组开标签各补四件套（stage 仅补一行 aria-pressed），同值表达式明确，无二义 |
| ④ 可复现 | **PASS** | 三视口三页稳定复现，driver 15 组合 ALL_DONE，截图 + data/results.txt 留证 |

## 4. 权威核实（行号）

- docs/laiyipao/design/2026-11-22-001-ai-visual-system.md:209-214 §1B.2.5 FilterBar：结果数 aria-live、筛选后焦点不得丢失；活动态 --accent-soft + --accent-ink。
- docs/laiyipao/design/2026-11-22-001-ai-visual-system.md:224-230 §1B.3 双端适配：焦点环都带 offset 且键盘可达（WCAG 2.4.7）。
- docs/laiyipao/specs/round120-filter-chip-keyboard/SPEC.md:9-14 缺陷陈述四件套；:18 队长裁定四件套含 aria-pressed；:47 不变量 aria-pressed 同值禁静态 true/false。
- laiyipao/miniapp/src/styles/r100ClickableView.contract.test.ts:26-35 8 处 CASES 含 stage 章节切换 chip（:34），但 :68-77 只断言 role/tabindex/keydown 三件套，无 aria-pressed —— stage 缺 aria-pressed 系 R120 补 aria-pressed 时的遗漏。
- 无反向权威排除启用态筛选 chip（R99 排除禁用态、R100 排除遮罩/装饰/在途态）。

## 5. 六组遗漏控件精确清单与改点

| # | 文件 | 行 | 控件 | 当前状态 | 改点 |
|---|---|---|---|---|---|
| 1 | announcements.vue | 78-84 | 公告时间筛选（全部/近7天/近30天，裸 view） | 四件套全缺；容器 :77 无 aria-label | 开标签补 role=button / tabindex=0 / @keydown.enter="annFilter = f.key" / :aria-pressed="annFilter === f.key"；容器建议补 aria-label「公告时间筛选」 |
| 2 | stage.vue | 88-103 | 章节切换（R100 已补三件套） | role=button/tabIndex=0 已在，缺 aria-pressed | 在 :96 后补 :aria-pressed="curChapter === ch.id"（仅一行） |
| 3 | reactions.vue | 42-43 | R19 贡献视图切换（次数/伤害，裸 text） | 四件套全缺；容器 :41 已有 aria-label「贡献视图切换」 | 两个 text 各补 role=button / tabindex=0 / @keydown.enter 同 handler / :aria-pressed="rdiView === 'count'" 与 "rdiView === 'damage'" |
| 4 | bag.vue | 168-174 | 技能图鉴元素筛选（全部/焰/冰/电/毒/动能，裸 text） | 四件套全缺 | 补 role=button / tabindex=0 / @keydown.enter="skillFilterEl = f.key" / :aria-pressed="skillFilterEl === f.key" |
| 5 | bag.vue | 175-179 | 只看已拥有（裸 text） | 四件套全缺 | 补 role=button / tabindex=0 / @keydown.enter="skillOwnedOnly = !skillOwnedOnly" / :aria-pressed="skillOwnedOnly" |
| 6 | me.vue | 149-155 | 我的页签（账号与防线/记录，裸 text） | 四件套全缺 | 补 role=button / tabindex=0 / @keydown.enter="meTab = t.key" / :aria-pressed="meTab === t.key" |

所有 aria-pressed 为同值布尔表达式（与 active/hit 状态类完全一致），符合 R120 §4:47 禁静态 true/false。@click 原样保留。

建议契约名：laiyipao/miniapp/src/styles/r122FilterChipRemnant.contract.test.ts（6 缺口 + 不变量：@click/class/:style/v-for 原样保留、令牌三锚点、零 --r122-、既有 R100/R120 契约仍在）。

## 6. 与 R120 的关系（为何是独立缺口而非重复立轮）

- R120 16 组 CASES 只覆盖 rank/bag 页签/enemies×2/equipment×2/reactions 元素×2/shop×2/skills×2/skins×2/battles/mastery；不含本轮 6 组。
- R120_A 侦察 §2 清单（10 页 51 处）亦不含这 6 组；R100 8 处 CASES 只覆盖 stage 章节三件套，无 aria-pressed。
- 本轮 6 组是不同页面、不同 handler、不同 class 的独立控件，补它们不会触碰 R120 已修的任何一组；属 R120 立轮时范围界定的遗漏，而非对其成果的返工。
- 队长本轮明确授权「四条件全中即立，勿因与前轮同类自我设限」，故按独立缺口立轮。

## 7. 真 Chromium 三视口坐实（5 页 × 3 视口 = 15 组合）

环境：dev server 后台 job bash-ddb4322d0c7e4aa9（127.0.0.1:5174，占位令牌 r122-qa-placeholder-token 仅内存，零真值）；driver 后台 job bash-77b0900ad8424f8a → ALL_DONE（exit 0）。init 合成 cfg version=r122-qa-v1（公告/反应伤害 impact/chapters/skills 数据），XHR+fetch patch 含 json()/text()。

| 页面 | 视口 | injected | isLogin | cw=sw | 缺口坐实 | Enter |
|---|---|---|---|---|---|---|
| me | 390/768/1280 | 1 | false | 是 | 2 页签 role=null/tabIndex=-1/ariaPressed=null | changed=false |
| bag | 390/768/1280 | 1 | false | 是 | 7 chip（6 元素 + 只看已拥有）role=null/tabIndex=-1/ariaPressed=null | changed=false |
| reactions | 390/768/1280 | 1 | false | 是 | 2 切换（次数/伤害）role=null/tabIndex=-1/ariaPressed=null；容器 aria-label 在 | changed=false |
| stage | 390/768/1280 | 1 | false | 是 | 章节 chip role=button/tabIndex=0 但 ariaPressed=null | role/tabindex 已可用 |
| announcements | 390/768/1280 | 1 | false | 是 | 3 筛选 role=null/tabIndex=-1/ariaPressed=null | changed=false |

15 组合全部 noOverflow=true、cw=sw、非登录页。data/results.txt 留 15 组原始 JSON。

## 8. 截图 SHA-256 表（15 张，目录 docs/laiyipao/audits/round122-b-filter-chip-remnant/screenshots/）

| 截图 | SHA-256 |
|---|---|
| announcements-1280.png | 7260756662e09a5bc4cdeb38a80749bd6e49d7b58d3ac502aac08db7425d6f09|
| announcements-390.png | 83844e052755c0cca8fe191a2800d64bc2961cb3dd88f3959fc57b986264c485|
| announcements-768.png | 50219d0f066c88636c1d7b09d315b29f32276f1dfa751a50431dcb100dd71088|
| bag-1280.png | e34522460cf8ac5d70111c9be141097b0e2802c733288b4d8c74404247af2b03|
| bag-390.png | 34e430e2093953620105e09b8486f95d634f0554829943b897878c051c8f15ef|
| bag-768.png | 875bdbe4b024718c7297d62fd804dabf073f8343a98e29c4f10d8f69ac0377f0|
| me-1280.png | c21fed7d70ef4cdef2bd0091e9f9509f9bccff5a66838fb4cbf2938dc6159ea2|
| me-390.png | 902a5a09964fe4585d2c0c1326b592dcd0849c7e64c724ce6c4d053f3f88a656|
| me-768.png | 4eaca8c7ad3587d7a95674cb8bb158857d3e6ea2feb29b2fec65e1d9c41505b1|
| reactions-1280.png | 42748418145c8fdc02271df8c884908b32c255b7b15b1b50afda650989041012|
| reactions-390.png | ce5ee16b14513ffac2487c3189dc0917f86bca182cc3bea3085cdbcaf1f62497|
| reactions-768.png | 49280ba7271848df7978652e7da0de990097e5a41e4259d99946c595c7e66a41|
| stage-1280.png | 9f1e5ffef455437b2fbacb83ba54c38667c2df8f5a76757c3991ad24b53c080a|
| stage-390.png | c6ce72c0c60ddece617eccbb83c822fd8f2976563e90d018b204c7387a680e58|
| stage-768.png | 6c6243486504920c2a76ef2712053ad6960ca2f85c102cfd159d85c9f1040254|

15 张全 UNIQUE（15/15）；另有 smoke-me-390.png 为冒烟图，不计入证据表。

亲读 5 张非登录页：me-390（指挥官档案 + AI 养成诊断 + 页签）、bag-768（AI 构筑诊断 + 元素统计）、reactions-390（反应图鉴 + 次数/伤害切换）、stage-390（关卡 + 章节 chip + 星级口径）、announcements-1280（公告 + 全部/近7天/近30天筛选），均真实页面、零横溢，缺口肉眼可见。

## 9. 诚实边界

- 后端 8080 未起，全合成数据（QA 玩家 / QA 公告 / 第二章·QA），占位令牌仅内存；非真实后端。
- stage-390「地形变化 undefined」「近7日新增未读0（列表无未读字段）」为合成 cfg 缺字段产物，非前端缺陷。
- Enter 探针在 5 页坐实 changed=false（键盘不改选中态）；role/tabIndex/ariaPressed 为编译后 DOM 实测属性，非源码推断。
- stage 章节 chip 的 role/tabindex 已由 R100 补齐，本轮只补 aria-pressed，不重复补三件套。
- 本报告为侦察裁定，未改任何业务/令牌/契约；改点与契约名仅为实施轮建议。

## 10. hygiene

- HEAD=8c7b4a3083fdd1bc02604cc36009c4ed2bd752ad 全程未变；tracked 干净（NONQ=0）；git diff --check RC0。
- 零 --r122- 前缀（laiyipao/miniapp/src grep items=0）；令牌三锚点未动。
- auth 四路径（laiyipao/deploy/.env / .local.keys / remote-config.env / laiyipao/server/.env）全 ABSENT；无 pem/key；零真值（仅回环 + 占位令牌）。
- 写域仅本报告（UNTRACKED）；证据截图与 data 脚本留 UNTRACKED 目录；自启 job bash-ddb4322d0c7e4aa9（dev server）与 bash-77b0900ad8424f8a（driver）需于收尾回收。

裁定人：same-route-reviewer（R122-B 聚焦侦察）。
