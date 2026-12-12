# R121 规范：七页结果数实时播报语义

## 1. 目标
miniapp 七个图鉴页的结果数文本（.result-count）在筛选后内容会更新，但缺少屏幕阅读器实时播报语义。本轮补齐 aria-live="polite"（权威逐字要求）与 role="status"（对齐 admin 正面范式），让筛选结果数变化可被辅助技术感知。

## 2. 权威依据
- docs/laiyipao/design/2026-11-22-001-ai-visual-system.md:209-214（§1B.2.5 FilterBar）：「结果数用 .result-count 文本实时更新并加 aria-live="polite"；筛选后焦点不得丢失」。
- 同仓 admin 九视图正面对照：ContentView/DefensesView/EconomyView/EquipmentView/BattlesView/LevelsView/RecomputesView/SkillsView/UsersView 的 result-count 均带 aria-live="polite"（多数并带 role="status"）。miniapp 七页全裸，构成明确双端不一致。

## 3. 范围（七页，仅展示层属性）
- pages/announcements/announcements.vue（约 39 行，开标签带 v-if="!loading && !loadFailed && items.length" 前缀）
- pages/enemies/enemies.vue（约 93 行）
- pages/equipment/equipment.vue（约 193 行）
- pages/gems/gems.vue（约 133 行）
- pages/reactions/reactions.vue（约 196 行）
- pages/skills/skills.vue（约 191 行）
- pages/skins/skins.vue（约 111 行）

改法：在每个 <text class="result-count"> 开标签内补 aria-live="polite" role="status"（announcements 保留 v-if 前缀）。每页 +1/-1 行， Surgical。

## 4. 不变量
1. admin 九视图不动（契约抽样断言 aria-live 保留）。
2. common.css .result-count 两处样式（约 345-350 与 1070-1073 行）不动。
3. R61/R101/R104 既有 aria-live 契约断言保留。
4. 业务代码零 --r121- 令牌。
5. 七页结果数文本节点与原有 class 保留。
6. 不碰 engine/replay/hash/score/settle/loot/tokens/后端。

## 5. 验收
- 契约 laiyipao/miniapp/src/styles/r121ResultCountLive.contract.test.ts：12 it（7 缺口 + 5 不变量），真实 fs.readFileSync 读源码，按 class="result-count" 锚点取开标签，不依赖行号。
- RED：7 缺口失败、5 不变量通过，exit 1（实测先 9 failed 系契约自身两处缺陷：admin 锚点过窄/common.css match 缺 g flag，队长已就地修复，修复后 7 failed|5 passed）。
- GREEN：实施后 12/12 通过。
- 真浏览器 QA：三视口验 aria-live/role 属性与 AX 树播报语义。

## 6. 诚实边界
- 本轮为纯静态展示层属性补全；筛选交互本身的焦点保持行为已在权威中约束但非本轮改点。
- RED 阶段契约自身两处断言缺陷由队长在规范轮写域内修复（详见 2026-11-28-001-red-evidence.md），实施轮不得借机改契约。
- 零真值：文档与契约不含密钥/token/口令/域名/IP/个人路径。
