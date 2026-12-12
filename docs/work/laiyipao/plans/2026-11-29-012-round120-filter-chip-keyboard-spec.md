# ROUND120 规范：筛选/切换 chip 键盘可达性契约

## 0. 立轮依据

聚焦侦察报告 docs/laiyipao/recon/2026-11-29-019-round120-a-filter-chip-keyboard-recon.md（128 行，四条件全中）。带选中态的筛选/切换 chip 是未被 R99/R100/R109/R110/R112/R118 覆盖的独立控件类。10 页 51 处 chip 组模板全部仅 @click + :class active/hit，无 role/tabindex/@keydown/@aria-pressed；真 Chromium 10页×3视口=30组合一致坐实 role=null、tabIndex=-1、原生可聚焦元素不含 chip、Enter 派发 active 不翻转。视觉 active 橙色高亮清晰但键盘不可达。

## 1. 缺陷陈述

筛选/切换 chip 是 toggle button 语义的一等交互控件，但当前仅为视觉可点的裸 view/text：
- 开标签缺 role="button"，辅助技术不识别为可交互控件；
- 缺 tabindex="0"，Tab 序列永不命中（真浏览器 tabHitChip=[]）；
- 缺 @keydown.enter，键盘 Enter 不改变选中态（真浏览器 enterChanged=false）；
- 缺 :aria-pressed，读屏用户无法获知当前筛选选中项。
权威唯一真源 docs/laiyipao/design/2026-11-22-001-ai-visual-system.md:209-214（FilterBar 筛选 chip 定义）、:230（键盘可达）、:926（WCAG 2.4.7 焦点可见）；同仓 R99/R100/R109/R110 契约已钉死 WCAG 2.1.1 三件套范式，R81 锁定容器 aria-label。无反向权威排除启用态筛选 chip（R99 排除禁用态、R100 排除遮罩/装饰/在途态，均不适用）。

## 2. 修复目标（供实施轮，10 页 16 组）

队长裁定：每处 chip 开标签补四件套，@click 原样保留：role="button"、tabindex="0"、@keydown.enter="<与 @click 完全相同的 handler>"、:aria-pressed="<与该 chip active/hit 状态类完全相同的布尔表达式>"（toggle button 标准语义，队长裁定必须纳入）。

16 组精确清单（组名 / @click handler / aria-pressed 表达式）：
1. rank 榜单切换 switchTab(t.key) / curType === t.key
2. bag 页签 bagTab = t.key / bagTab === t.key
3. enemies 类别筛选 categoryFilter = c.key / categoryFilter === c.key
4. enemies 元素克制行 counterElement = el / counterElement === el
5. equipment 全部 r3Slot = 空串 / r3Slot === 空串
6. equipment 部位 r3Slot = b.slot / r3Slot === b.slot
7. reactions 全部 r3Element = 空串 / r3Element === 空串
8. reactions 元素 r3Element = el / r3Element === el
9. shop 全部 r3Group = 空串 / r3Group === 空串
10. shop 分组 r3Group = g.key / r3Group === g.key
11. skills 全部 r3Element = 空串 / r3Element === 空串
12. skills 元素 r3Element = el / r3Element === el
13. skins 全部 keyword = 空串 / !keyword
14. skins 稀有度 keyword = rarityLabel(r) / keyword === rarityLabel(r)
15. battles 结果筛选 filter = f.key / filter === f.key
16. mastery 流派页签 curFamily = f.family / curFamily === f.family

## 3. 敌人页元素克制行语义裁定（队长指定）

enemies.vue:59-67 的 .chip-row .chip（元素克制排行行）纳入契约。依据：该行每个 chip 同样绑定 @click="counterElement = el" 改写当前选中元素、:class="{ hit: counterElement === el }" 表达选中态、:style 给选中项上元素色——为可点击、带选中态的切换控件，与筛选 chip 属同一缺陷类（键盘不可达）。与同页 CATEGORY_FILTERS 类别筛选行的唯一差异是 class 用 hit 而非 active、有 :style 元素色，不影响交互语义。契约以 class="chip tap" + @click="counterElement = el" 双锚点独立定位第 4 个缺口 case，aria-pressed 同值表达式 counterElement === el，不改 :style 上色逻辑。

## 4. 不变量（改前全绿）

- R81 容器 r3-filter aria-label 保留（skills 按元素筛选技能 / equipment 按部位筛选装备 / reactions 按元素筛选反应 / shop 商品分类筛选）。
- 令牌三锚点 tokens.css:14-16 不漂移。
- 10 页业务与令牌零 --r120- 前缀。
- chip 选中态表达式原样保留（aria-pressed 必须与之同值，禁静态 true/false）。
- R111 --accent-ink: #ff8659 与 common.css .r3-filter .r3-chip.active 消费点不动。
- R81/R99/R110/R111 既有契约仍在；16 组原 @click handler 与 class 原样保留。

## 5. 契约结构（r120FilterChipKeyboard.contract.test.ts，23 it）

真实 fs.readFileSync 读 10 页 vue + tokens.css + common.css + 4 个既有契约，禁止内嵌实现副本。chipBlock 按 class + @click handler 双锚点，用 lastIndexOf 取 <text>/<view> 起始、indexOf(>) 取闭合，不依赖行号，容忍 battles 多模板分支与上游插行。const BS=String.fromCharCode(92) 单次拼接正则反斜杠（规避 R112 双写坑）；所有箭头函数参数显式类型标注（规避 vue-tsc TS7006）。16 缺口 it（每 chip 组一个）断言四件套，改前必失败；7 不变量 it 改前全通过。

## 6. RED 验证口径

命令：cd laiyipao/miniapp && npx vitest run src/styles/r120FilterChipKeyboard.contract.test.ts（勿指定 vite.config.ts）。实测 VITEST_RC=1、16 failed | 7 passed (23)、无 PARSE_ERROR，两次复跑 Duration 393ms / 296ms 一致；逐字日志 RED-raw.log（363 行）。vue-tsc --noEmit 实测 TSC_RC=0、零 error TS、零 r120FilterChipKeyboard 相关错误。

## 7. 写域 hygiene

唯一写域：docs/laiyipao/specs/round120-filter-chip-keyboard/{SPEC.md,2026-11-28-001-red-evidence.md,RED-raw.log} + laiyipao/miniapp/src/styles/r120FilterChipKeyboard.contract.test.ts，全部 UNTRACKED。禁改业务 vue / .gitignore / 令牌 / 既有契约 / admin；零真值；HEAD 未变。