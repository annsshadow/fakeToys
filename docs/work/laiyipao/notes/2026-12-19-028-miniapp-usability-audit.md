# 2026-12-19 t426：laiyipao 玩家端 miniapp 逐页面可用性排查（按钮→调用→封装→端点对照）

## 任务与结论

对 `laiyipao/miniapp` 全部 22 个注册页面 + 2 个组件做「用户动作 → 前端 API 封装 → 服务端端点」的端到端可用性对账，只认可实证的 S 级缺口（死按钮/假交互/空实现/接口缺失/成功后不刷新/异常吞掉/只取第一页）。已知不重复报：分享入口(t394)、战斗埋点(t421)、通讯录分页(t321)。

**结论：S 级明确缺口 0 条，本轮零代码改动。** 符合契约「宁缺毋滥：若入口已完整，如实写无可执行缺口并停止，不凑数」。该 miniapp 历经 140+ 轮迭代，所有按钮、写操作刷新、错误处理、竞态守卫、分页、失败诚实展示均已闭合。

## 取证方法（四维度客观扫描 + 人工复核）

1. **死按钮扫描**：脚本提取每个 `.vue` template 中 `@click/@tap/@keydown` 绑定标识符 vs `<script setup>` 中定义的函数/变量。
2. **封装 0 调用扫描**：脚本提取 `api/client.ts` 全部 `export function`，在全 src 统计调用点。
3. **成功后不刷新扫描**：脚本提取所有 `await api.*` 调用点并打印后 4 行，检查写操作后是否刷新 store/列表。
4. **人工复核可疑样本**：对无 api import 的页面（enemies/skins/endgame）、按钮最多的页面（me 22 clicks / bag 24 clicks / battle 25 clicks）、核心玩法写操作（challengeDefense）逐段读源码。

## 扫描结果

### 维度 1：死按钮 = 0
脚本仅报 2 个疑似，人工复核均为误报：
- `battle.vue :: unlockSfx` —— 在 `battle.vue:523` 从 `@/audio/sfx` import，根 `@click="unlockSfx()"`(:2) + 手势解锁(:1874) 真实调用。
- `index.vue :: m` —— `v-for="m in playMenus"` / `v-for="m in codexMenus"` 的局部变量（:288/:301），`@click="go(m.path)"` 调用真实存在。

### 维度 2：封装存在但 0 调用 = 0
`api/client.ts` 76 个 `export function` 全部在全 src 有调用点。无「端点已封装但前端从未触发」的死接口。

### 维度 3：写操作成功后不刷新 = 0
所有写操作后均按服务端权威刷新，逐条抽样：
| 页面 | 写操作 | 刷新动作 |
|---|---|---|
| bag | `saveEquippedEquipment`(:716/:737) | `myEquipments` + `refreshProfile` + `loadEquipment` |
| bag | `washGem`(:871)/`equipGem`(:915)/`unequipGem`(:940) | splice 新 gem + `refreshProfile` |
| bag | `upgradeSkill`(:1107)/`synthesizeSkills`(:1146) | wallet 更新 + `refreshProfile`(+`loadLoadout`) |
| bag | `saveCurrentPreset`/`deletePreset`/`setCurrentPreset`/`applyPreset`(:1324-1388) | `loadPresets`/`loadGems`/`refreshProfile` |
| mastery | `allocateMastery`(:336)/`resetMastery`(:383) | points/nodes + `refreshProfile`/`refreshWallet` |
| me | `changePassword`(:1185)/`upgradeAccount`(:1241)/`updateNickname`(:1300) | 结果提示 + `refreshProfile` |
| me | `saveDefense`/`deleteMyDefense`(:1542)/`challengeDefense`(:1664) | `refreshWallet`+`loadDefenses`+两份历史重拉(:1679-1684) |
| shop | `buyItem`(:412) | `load()` 重拉（买了几个 + 余额都以服务端为准） |
| signin | `claimTask`(:520)/`claimOfflineReward`(:397)/`redeem`(:536) | `refreshWallet`+`load()` |
| mail | `claimMail`(:42) | 就地 `item.claimed=true` + 服务端 reward |
| battle | `abandonBattle`(:1774) | `refreshWallet` + 退款提示 |
| reactions | `applyAdvice`(:646) | `fetchAdviceAction` 重拉 + 成功/失败诚实提示 |

### 维度 4：无 api 页面人工复核 —— 均有真实落点
- `enemies.vue`（CLICK_COUNT=7）：全部为本地筛选/展开/克制排行/滚动（`@click="categoryFilter=c.key"` / `toggleEnemy(en.id)` / `r4FocusEnemy()` / `loadPage()`）；数据来自 `store.config.enemies`，`loadPage()` 幂等加载（:327-348），空态明确标注「抗性数据来自服务端 /config，配置未到位时不伪造」。无假交互。
- `skins.vue`（CLICK_COUNT=5）：同款筛选/滚动/重载，明确标注「当前版本皮肤暂无获得途径，图鉴用于了解被动机制」(line 109)——诚实告知，非假交互。
- `endgame.vue`（CLICK_COUNT=2）：两个按钮 `go('/pages/signin/signin')` / `go('/pages/mail/mail')` 均真实 `uni.navigateTo`(:22-24)，是任务/邮件入口聚合页。
- `share/share.vue`（CLICK_COUNT=0）：落地页无按钮符合设计——`onLoad` 解析 code → `api.resolveShareCard`(:51) → `uni.redirectTo` 跳权威关卡；成功/失败均有提示。

## 已知不重复报（前序任务已修，本轮确认仍闭合）

- 分享入口闭环（t394/t387/t386）：`index.vue` 榜单分享、`ShareChallengeCard.vue` 分享码生成+复制、`share.vue` 落地解析，全链路接通。
- 战斗埋点（t421）：`battle.vue` `battle_start`/`battle_end`/`battle_abandon` 已接 `track`。
- 分页：列表页（battles/me 各 history）均有 cursor/offset 分页 + `loadMore`，无「只取第一页」。

## 失败/异常处理的诚实性（抽样）

- `verify.vue:477`：拉取 replay 失败时清掉上一次结论，避免「一致」与错误并存（P2-11 已修）。
- `bag.vue:845/:1306`：`fetchGems`/`fetchPresets` 失败保留上次成功结果、不抹成「没有」，上屏原因可重试。
- `index.vue:398`：`fetchAnnouncements` 失败保留已有内容。
- 竞态守卫：`battles.vue` `listReqSeq`/`detailPanelSeq`、`me.vue` `battleDetailReqSeq`/`defensesReqSeq`、`signin.vue` `loadSeq`、`share.vue` 解析后复核——陈旧响应全部丢弃。

## 门禁

本轮零代码改动、无 RED→GREEN（无缺口可修，故不凑数制造测试）。按契约要求跑文本门禁确认未破坏：

| 门禁 | 命令 | 退出码 |
|---|---|---|
| type-check | `npm run type-check`（laiyipao/miniapp，`vue-tsc --noEmit -p tsconfig.json`） | **0**（无输出） |
| check-docs-integrity | `node scripts/check-docs-integrity.mjs` | **0**（63 份 solutions、67 module 路径、51 正文路径、18 互链，失效 0；tracked 7009 文件、`.tmp-*` 0；规模指标 5 项） |
| 定向 vitest | 无新增测试（零改动），未跑 | N/A（无缺口可修，不凑数制造测试） |

> 说明：本轮零代码改动、无 RED→GREEN（无缺口可修，故不凑数制造测试）。取证用临时脚本（`.tmp-audit-pages.ps1`/`.tmp-deadbtn.ps1`/`.tmp-uncalled.ps1`/`.tmp-apirefresh.ps1`）已全部删除，未遗留在仓库（integrity 报 `.tmp-*` 临时产物 0 已确认）。

## 未验证项 / 限制

- 本次为纯静态取证（脚本 + 源码阅读），未在真机/模拟器跑端到端；「按钮可用」结论基于绑定函数存在、调用链完整、端点存在三层证据，非运行时冒烟。
- 死按钮/0 调用脚本为正则启发式，可能有边界误报（已人工复核全部命中项）；对未命中的页面结合人工抽读（me/bag/battle/enemies/skins/endgame/share）降低漏报风险。
- 定向 vitest 未跑（零代码改动、无新增测试可定向）；type-check 与 check-docs-integrity 已实测退出码 0，见上表。
