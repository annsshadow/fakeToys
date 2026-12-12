# ROUND122 规范：筛选/切换 chip 四件套范围遗漏（test-first RED）

## 0. 立轮依据

聚焦侦察报告 docs/laiyipao/recon/2026-11-29-028-round122-b-play-recon.md（117 行，四条件全中，队长已核实 6 组源码并裁定立轮）。R120 已为 10 页 16 组带选中态 chip 补四件套（role=button + tabindex=0 + @keydown.enter 同名 handler + :aria-pressed 同值），但全量扫描发现同仓另有 6 组启用态筛选/切换 chip 未纳入 R120 的 16 组 CASES，也未纳入 R100 契约（R100 仅覆盖 stage 三件套、无 aria-pressed）。这 6 组是 R120 实施的范围遗漏（scoping miss），属独立控件缺口而非返工。真 Chromium 5 页×3 视口=15 组合坐实：5 组裸 view/text 的 role=null / tabIndex=-1 / ariaPressed=null / Enter 不翻转；stage 章节 role=button / tabindex=0（R100 已补）但 ariaPressed=null。

## 1. 缺陷陈述

6 组带选中态（active/hit）+ @click 的启用态 chip 仍为裸 view/text，缺 toggle button 标准语义：
- 缺 role="button"，辅助技术不识别为可交互控件；
- 缺 tabindex="0"，Tab 序列永不命中；
- 缺 @keydown.enter，键盘 Enter 不改变选中态；
- 缺 :aria-pressed，读屏用户无法获知当前选中项。
权威唯一真源 docs/laiyipao/design/2026-11-22-001-ai-visual-system.md:209-214（FilterBar 筛选 chip 定义、结果数 aria-live、筛选后焦点不得丢失）、:230（双端焦点环键盘可达）、:926（WCAG 2.4.7 焦点可见）；R120 SPEC.md:13 明确缺 aria-pressed 读屏用户无法获知选中项、:18 队长裁定四件套必须纳入、:47 禁静态 true/false。无反向权威排除：R99 排除禁用态、R100 排除遮罩/装饰/在途态，均不适用本轮 6 组启用态筛选/切换。

## 2. 修复目标（6 组精确改点）

队长裁定：每处 chip 开标签补四件套，@click / :class / :style / v-for 原样保留。四件套 = role="button" + tabindex="0" + @keydown.enter="<与 @click 完全相同的 handler>" + :aria-pressed="<与该 chip active/hit 状态类完全相同的布尔表达式>"。

1. announcements.vue:78-84 公告时间筛选（裸 view，class="filter-chip"，handler: annFilter = f.key，stateKey: active，pressed: annFilter === f.key）；容器 :77 建议补 aria-label（非契约强制）。
2. stage.vue:88-97 章节切换（R100 已补 role/tabindex/keydown 三件套，仅补 :aria-pressed="curChapter === ch.id" 一行；契约 scope=pressed-only，只断言 aria-pressed，不重复三件套）。
3. reactions.vue:42-43 贡献视图切换（裸 text×2，class="r19-toggle-btn"，handler: rdiView = 'count' / rdiView = 'damage'，stateKey: active，pressed 同值）；容器 :41 已有 aria-label="贡献视图切换"。
4. bag.vue:168-174 技能图鉴元素筛选（裸 text，class="chip tap"，handler: skillFilterEl = f.key，stateKey: hit，pressed: skillFilterEl === f.key）。
5. bag.vue:175-179 只看已拥有（裸 text，class="chip tap"，handler: skillOwnedOnly = !skillOwnedOnly，stateKey: hit，pressed: skillOwnedOnly）。
6. me.vue:149-155 我的页签（裸 text，class="chip tap"，handler: meTab = t.key，stateKey: hit，pressed: meTab === t.key）。

reactions 组两控件在同一 it 内循环断言（组数 6 = 缺口 it 数 6）。

## 3. 不变量（改前全绿）

- 令牌三锚点 tokens.css:14-16 不漂移（--lyp-token-version / --lyp-r3-version / --lyp-r6-version）。
- 5 页业务与令牌零 --r122- 前缀。
- 6 组原 @click + class + :class 状态类表达式原样保留（aria-pressed 须与之同值）。
- 6 组禁静态 aria-pressed="true"/"false"。
- stage 三件套（R100）保留；R100/R120 既有契约仍在。
- reactions 贡献视图容器 aria-label="贡献视图切换" 保留。

## 4. 契约结构（r122FilterChipRemnant.contract.test.ts，12 it）

真实 fs.readFileSync 读 5 页 vue + tokens.css + 2 个既有契约，禁止内嵌实现副本。6 CASES 按 class + @click handler 双锚点 chipBlock（lastIndexOf 取 <text>/<view> 起始、indexOf(>) 闭合），不依赖行号，bag 两处同 class 用 handler 区分、reactions 两控件组内循环。const BS=String.fromCharCode(92) 单次拼接（规避 R112 双写坑）；箭头参数显式类型标注（规避 vue-tsc TS7006）。6 缺口 it（stage 仅 aria-pressed，其余四件套）改前必失败；6 不变量 it 改前全通过。

## 5. RED 验证口径

命令：cd laiyipao/miniapp && NO_COLOR=1 npx vitest run src/styles/r122FilterChipRemnant.contract.test.ts --reporter=verbose（勿指定 vite.config.ts）。实测两次均 VITEST_RC=1、6 failed | 6 passed (12)、Duration 254ms / 一致性复跑，无 PARSE_ERROR、无定位失败。逐字日志 RED-raw.log。失败全为 6 个真实缺口（announcements/stage/reactions/bag×2/me），6 不变量 RED 期即绿，无死变量。

## 6. 写域 hygiene

唯一写域：docs/laiyipao/specs/round122-filter-chip-remnant/{SPEC.md,2026-11-28-001-red-evidence.md,RED-raw.log} + laiyipao/miniapp/src/styles/r122FilterChipRemnant.contract.test.ts，全部 UNTRACKED。禁改业务 vue / .gitignore / 令牌 / 既有契约 / admin；零真值；HEAD=8c7b4a3083fdd1bc02604cc36009c4ed2bd752ad 未变。
