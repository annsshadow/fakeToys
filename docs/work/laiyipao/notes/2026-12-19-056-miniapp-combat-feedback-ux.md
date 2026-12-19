# t535 小游戏战斗表现增强：反馈 / 信息 / 动效 / 操作反馈

日期：2026-12-19
任务：t535（attempt 2，attempt_id a883a8d1-cf5c-4293-98a1-c4d6cedc6d55）
范围：`laiyipao/miniapp`，四项硬要求 + 一项可选（HUD 对齐）。

## ① 排查与取证（先看清现状再动手）

- `src/render/presentation.ts`：`PresentationPlanner` 已有完整 cue 编排（对象池复用、reducedMotion 抑制、`damageNumber / sound / hitstop / reactionFlash / impactBurst / combo` 等）。`presentation.test.ts` 对 cue 序列、池容量、零分配都有精确断言。
- `src/render/canvas.ts`：`applyPresentationCues` 此前只消费 `hitstop / reactionFlash / impactBurst / combo`；`damageNumber` cue 被**丢弃**（每帧只画最新一发，连发时数字一闪而过）。
- `src/pages/battle/battle.vue`：结算面板 `.stars-big` 三颗星同帧出现，三星与两星只有亮星数不同，没有入场仪式感。
- `src/pages/stage/stage.vue`：体力不足只 `uni.showToast` 一下就结束，按钮本身没有任何变化；连点无反馈，也不知道差多少体力。
- 结论：表现编排层是好的，缺口在**渲染消费面与页面反馈面**，因此修复集中在 canvas/battle/stage 三处，并保持 `presentation.ts` 的 cue 序列不变（既有断言不破）。

## ② 实施

### 反馈：伤害数字叠层（`src/render/damagePopStack.ts`）
- 固定容量 4、槽位对象复用（零稳定帧分配）。`at(0)` 永远是最新一发：贴锚点、满字号；更旧的逐层上浮 16px、缩小 0.12（下限 0.6）。
- 溢出丢最旧；寿命 480ms，`advance` 用写指针压缩、不分配；NaN/Infinity 归零，画布上永不出现 `NaN`。
- `canvas.ts`：`applyPresentationCues` 新增 `damageNumber` 分支入栈；`drawPresentationOverlay` 用纯 `fillText` 绘制叠层（**不进** `drawPopups` 队列，既有「弹窗上限 8 条」精确计数不受影响）。

### 信息：反应命中档位标签（`src/render/reactionHint.ts`）
- 复用编排层已有的 `tier`（2 克制 / 1 抗性 / 0 免疫），产出 `蒸汽爆发 · 克制` 这类明确文字；颜色与 `REACTION_FLASH_COLOR` 同语义（绿/灰/蓝），判据不重写。
- 非法 tier 夹到合法档；未知反应 key 回退原文，不吞数据。
- `canvas.ts` 覆盖层按与边缘闪同寿命绘制该标签（`fillText`，不碰形状计数）。

### 动效：结算星级入场（`src/pages/battle/settleRatingMotion.ts`）
- `settleRatingMotion(stars, reducedMotion)` 纯函数：三星 `rating-gain-3`（错峰 70ms）、两星 `rating-gain-2`（55ms）、一星 `rating-gain-1`（不叠）、0 星/非法/`reduced-motion` 一律 `rating-static` 且零延迟。
- `battle.vue`：`.stars-big` 绑定 `ratingMotion.className`，每颗星绑定 `animationDelay`；CSS 只负责 `star-pop` 动画本身，并保留 `prefers-reduced-motion` 兜底。

### 操作反馈：选关页体力门禁（`src/pages/stage/energyGateFeed.ts`）
- `energyGateFeedback(cost, energy)` 产出 `体力不足：本次 6，当前 0，还需 6 体力`；数字来自真实关卡配置与钱包，不写死；非法输入夹到 0，不产出 NaN 文案。
- `stage.vue`：按钮旁常驻该文案；点击且体力不足时 `toast + shake`（先摘类再于 `nextTick` 挂上，连点可重复触发；500ms 后自动摘掉；`prefers-reduced-motion` 下不抖）。
- **契约不变**：可进入的关卡即使体力不足仍照常导航，真正的门禁在服务端（既有测试 `startBattle：可进入 → 携带关卡号跳转战斗页（即使体力为 0，也由服务端裁定）` 保持原样）。

## ③ 测试（先红后绿）

新增/追加：
- `src/render/damagePopStack.test.ts`（6）：叠层顺序与缩放、容量 4 溢出丢旧、槽位复用、寿命淘汰保持顺序、分批淘汰、非法值归零。
- `src/render/reactionHint.test.ts`（5）：三档标签/颜色、未知 key 回退、非法 tier 夹取。
- `src/pages/battle/settleRatingMotion.test.ts`（6）：三档节奏、0 星/非法、reduced-motion 全静态、上限夹取。
- `src/pages/stage/energyGateFeed.test.ts`（4）：0/6、3/6、刚好够、非法输入。
- `src/pages/stage/stage_energy_feedback.test.ts`（4，组件级）：shake + 常驻文案、真实差额、500ms 摘类、充足时不抖不提示且导航、未解锁关连点两次 shake 可重复且始终不导航。
- `src/render/canvas.test.ts` 追加（3）：damageNumber 叠层可见且字号有阶梯、最多 4 发溢出丢旧、reactionFlash 档位标签落字与颜色；`StubContext` 增加 `fonts` 快照（只加记录，不改既有断言）。
- `src/pages/battle/battle.test.ts` 追加（2）：结算三星 `rating-gain-3` + 逐星 `animation-delay`；`reduced-motion` 下 `rating-static` + 零延迟。

RED（旧代码）：
- 4 个新纯模块测试：`Error: Cannot find module './damagePopStack'` 等（模块尚不存在）。
- 组件级体力反馈：`AssertionError: expected [ 'btn', 'btn-primary', …(2) ] to include 'shake'`；文案用例 `Cannot call text on an empty DOMWrapper.`

GREEN：
- 定向：如上文件全部通过（energy 8/8；纯模块 17/17；canvas 49/49；battle 81/81）。
- 全量：`Test Files 305 passed | 1 skipped (306)`，`Tests 2713 passed | 2 skipped (2715)`。
- `npm run type-check` EXIT=0，`npm run type-check:test` EXIT=0。
- `node scripts/check-docs-integrity.mjs`（仓库根）见下。

## ④ 注入反证（必须精确变红）

把 `stage.vue` 的 `energyGateText` 计算改成恒返回 `''`：
- 失败：`stage_energy_feedback.test.ts` 2 failed（`AssertionError: 体力不足必须在按钮旁留下可读文案: expected false to be true`），另外两条不相关用例仍绿。
- 还原后 SHA256 前后一致：`57A41AD3111B2392DD538B47D1076A5025C755FF063C08C3E0D5B3D63847AD06`。

## ⑤ 限制与未做

- 可选 HUD 对齐：本轮未动 `waveProgressHud` 布局；元素层 HUD 已在上几轮做过对齐。
- `presentation.ts` 的 cue 序列未改（避免破坏既有精确断言）；新增表现全部在渲染消费面。
- 新增 CSS 动画在真机上的观感需要在微信开发者工具里目视复核（无头测试只验证 class/style 派生，不验证像素）。
