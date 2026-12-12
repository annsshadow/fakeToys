# R120-A 聚焦侦察报告：筛选/切换 chip 键盘可达性

## 0. 元信息

- 任务：t367 / R120-A 聚焦侦察
- attempt：64abd7e4-59b7-47ab-82c5-c038b88d6b4e
- 基线 HEAD：5c0475b3de5a8194a0ddaae8ca9251d33d21cb6a（全程未变）
- 工作根：D:/WORKSPACE/fakeToys/.agents/worktrees/dsh-d0bc4721-3248
- 环境：agent-browser 0.41.1；H5 静态 dist server 127.0.0.1:5201；init-script r120-init.js 合成 config/token 占位（零真值）
- 授权：全局完全侦察自由，四条件全中即立候选，不因与既有轮次同维度自我设限。

裁定：**立候选 1 项**。带选中态的筛选/切换 chip 是未被 R99/R100/R109/R110/R112/R118 覆盖的独立控件类，四条件全中。

## 1. 四条件裁定表

| 条件 | 判定 | 决定性依据 |
|---|---|---|
| ① 真实缺陷 | 成立 | 真 Chromium 10页×3视口=30组合一致：chip role=null、tabindex 属性缺失、tabIndex=-1、原生可聚焦元素计数不含 chip；键盘探针 tabHitChip 为空、Enter 派发 active 态不翻转。视觉可点（active 橙色高亮）但键盘不可达 |
| ② 权威口径 | 成立 | 2026-11-22-001-ai-visual-system.md:209-214 定义 FilterBar 筛选 chip、:230 键盘可达、:926 WCAG 2.4.7；同仓 R99/R100/R109/R110 契约注释钉死 WCAG 2.1.1 三件套范式；反向权威排查后禁用态/遮罩/在途态排除项均不适用本轮对象 |
| ③ 修复目标唯一 | 成立 | 每处开标签补 role=button + tabindex=0 + @keydown.enter 同名 handler（内联复用 @click 表达式），展示层单行改动，零业务/数值/令牌改动；aria-pressed 仅作建议由规范轮定夺 |
| ④ 可真浏览器坐实 | 成立 | 现状 enterChanged=false 与 tabIndex=-1 已坐实缺口；补后可复验 Tab 命中 + Enter 切换、active 态迁移 |

## 2. 静态候选清单（10 页 51 处 chip 组，模板全部仅 @click + :class active）

| 页 | 模板锚点 | handler | DOM 探针命中数/视口 |
|---|---|---|---|
| rank | :23-32 .tab.r3-chip | switchTab(t.key) | 3 |
| bag | :52-59 .chip.r3-chip.tap | bagTab = t.key | 4 |
| enemies | :47-54 .chip.r3-chip.tap（类别）+ :59-63 克制行 | categoryFilter = c.key 等 | 12（含克制行，见诚实边界） |
| equipment | :39-44 .r3-chip | r3Slot 赋值 | 1（合成数据无装备项，见诚实边界） |
| reactions | :28-33 .r3-chip | r3Element 赋值 | 6 |
| shop | :46-51 .r3-chip | r3Group 赋值 | 1（合成数据无商品项，见诚实边界） |
| skills | :57-62 .r3-chip | r3Element 赋值 | 6 |
| skins | :73-86 .r3-chip | keyword 赋值 | 5 |
| battles | :28-37 .filter-chip.r3-chip | filter = f.key | 3 |
| mastery | :80-94 .tab-chip | curFamily = f.family | 8 |

所有 chip 开标签均为裸 view/uni-text，只有 @click 与 :class="{ active: ... }"，无 role/tabindex/@keydown 任一项。

## 3. 真浏览器坐实（30 组合）

每页 × 390/768/1280 三视口，逐组合读 DOM 属性。全部 30 组合：isLogin=false、chip role=button 计数 0、tabindex=0 计数 0、tabIndex<0 计数等于该页 chip 数、cw=sw 零横溢。

| 页 | chip 数 | role=button | tabindex=0 | tabIndex<0 | 三视口数据 |
|---|---|---|---|---|---|
| rank | 3 | 0 | 0 | 3 | 390/768/1280 一致 |
| bag | 4 | 0 | 0 | 4 | 一致 |
| enemies | 12 | 0 | 0 | 12 | 一致 |
| equipment | 1 | 0 | 0 | 1 | 一致 |
| reactions | 6 | 0 | 0 | 6 | 一致 |
| shop | 1 | 0 | 0 | 1 | 一致 |
| skills | 6 | 0 | 0 | 6 | 一致 |
| skins | 5 | 0 | 0 | 5 | 一致 |
| battles | 3 | 0 | 0 | 3 | 一致 |
| mastery | 8 | 0 | 0 | 8 | 一致 |

键盘探针（rank 390 / skills 1280）：nativeFocusableCount 分别为 1 与 2（均为页内 input/搜索框，非 chip），tabHitChip 数组为空（Tab 序列从不命中 chip），对未选中的 chip 派发 Enter 后 activeBeforeEnter=false、activeAfterEnter=false、enterChanged=false（无 @keydown.enter 处理器）。

亲读 2 张非登录页截图：chip-rank-390.png 显示排行榜「战力榜」橙色 active 高亮；chip-skills-390.png 显示技能图鉴元素筛选「全部」橙色 active 高亮。视觉可点，键盘不可达——两类证据互补。

## 4. 权威核对

- 2026-11-22-001-ai-visual-system.md:209-214（§1B.2.5 FilterBar）：H5 横向滚动 chip、活动态 soft 底 + ink 字、结果数 aria-live、筛选后焦点不得丢失——证明 chip 是规范定义的一等交互控件。
- 2026-11-22-001-ai-visual-system.md:230：交互载体 chip、焦点环带 offset 且键盘可达。
- 2026-11-22-001-ai-visual-system.md:926（§9 底线 3）：键盘可达且焦点可见（WCAG 2.4.7），双端已有守卫与自动测试。
- WCAG 2.1.1（键盘）：由 R99/R100/R109/R110 契约注释逐字钉死；同仓已多轮在 H5 对裸控件立三件套，无反向权威排除筛选 chip。
- 反向权威排查：R99 排除的是禁用态（mastery 重铸、shop 购买）；R100 排除的是遮罩/装饰/在途态表单按钮；本轮 chip 均为启用态筛选切换（active 是选中态非禁用态），排除项不适用。

## 5. 不重复论证（逐一对照既有轮次）

- R99（text.link 19处）：对象是 .link class 的操作文本（熔炼/装备/复制/改名等），非筛选控件；本轮对象是 .r3-chip/.tab-chip/.filter-chip 带 active 选中态的筛选切换 chip。
- R100（交互行8处）：契约 CASES 只有 battle-row/ann-item/resist-toggle/action-card/grid-item×2/mg-row/elem-chip/chapter-chip，经 grep 核实不含 r3-chip/filter-chip/tab-chip；其侦察报告 §1 D 虽提及「筛选 chip / rank tab / mastery tab-chip」为同型，但未纳入契约、未立案，切入维度是交互行（展开/跳转）而非带选中态的筛选切换。本轮正式立案并覆盖 10 页全部筛选 chip。
- R109（CTA 10处）：r12-priority-cta/r3-ai-cta 引导跳转入口，非筛选。
- R110（清除搜索6页）：class=clear-search 的清空按钮，非筛选 chip。
- R112（R7 对比弹层）/ R118（R14 对比弹层）：dialog 语义/ESC/Tab 陷阱/焦点归还，非 chip。
- R81：仅锁 skills 容器 r3-filter 的 aria-label，chip 本身仍键盘不可达——容器语义不替代控件可达性。

结论：筛选/切换 chip 是未被既有轮次覆盖的独立控件类，立轮不构成重复。

## 6. 改点建议（规范/实施轮采纳）

范式沿用 R99/R100/R109/R110：开标签补 role="button" tabindex="0" @keydown.enter="<同名 handler>"，@click 保留不动。

- rank.vue:24-30 switchTab(t.key)；bag.vue:53-59 bagTab = t.key；enemies.vue:48-54 categoryFilter = c.key；equipment.vue:40-43 r3Slot 赋值；reactions.vue:29-32 r3Element 赋值；shop.vue:47-50 r3Group 赋值；skills.vue:58-61 r3Element 赋值；skins.vue:74-85 keyword 赋值；battles.vue:29-37 filter = f.key；mastery.vue:82-92 curFamily = f.family。
- 选中态建议（规范轮定夺）：因 chip 带 :class active，可补 aria-pressed 表达切换态；本轮仅提建议，不改 handler 语义。
- 建议契约 r120FilterChipKeyboard.contract.test.ts：真实 fs.readFileSync 读 10 页 vue，按 class + @click handler 双锚点断言三件套，不变量锁 active 态语义、R81 aria-label 容器、令牌三锚点、零 --r120-，先 RED 再 GREEN。

## 7. 诚实边界

- 数据由 init-script 合成（占位令牌 r120-qa-placeholder-token、回环 127.0.0.1:5201），但缺陷落在编译后 DOM 属性层，合成数据不影响裁定。
- enemies 探针命中 12 个 chip 含「元素克制排行」行（.chip-row .chip 选择器覆盖两类），该类同为可点击切换控件，属同一缺陷类；筛选 chip 本体为 CATEGORY_FILTERS 部分。
- equipment/shop 合成数据无装备项/商品项，仅渲染「全部」1 个 chip；真实数据下 v-for 会渲染更多，但同为 .r3-chip 裸标签，缺陷同质。
- rank 页截图出现「undefined 分」为合成夹具 leaderboard 缺 score 字段产物（参照 R117 教训，后端 int64 json:score 必填恒输出），非前端缺陷，不作为本轮证据。
- 真 Tab 探针用合成 KeyboardEvent 派发（uni-app 容器可能截留焦点），不作为键盘命中的决定性证据；决定性证据为 tabIndex=-1 + role=null + 原生可聚焦元素不含 chip + enterChanged=false。

## 8. 截图 sha256 表（13 张）

| 截图 | sha256 |
|---|---|
| chip-rank-390 | 0057159e5a88be9588762df7ab5f0706906c4cb87e7ade88c73f97c8c2a6db7c |
| chip-rank-768 | aee1602c12788b6ce6f6ad40e86477a11cbc249012bbf21e813e8e133111397d |
| chip-rank-1280 | 1326ab01ec0ffb2c0225f7a87967b59771cef7126c812dae0379505bf506e68b |
| chip-bag-390 | aad747baa7c550f184b0830c3fbb8f8ff10fdaa4d93b95bd88298e4413642979 |
| chip-bag-768 | e654581f9ed157685620a2dccb96f6a7a11c08e8e43040515cf57c2dca6855eb |
| chip-enemies-390 | db945044b97484f4ac8d707aa981d4015e9130530f755b2e36609f4c8d485952 |
| chip-equipment-390 | b1c7c45d6f567c63e235c5fe604f15bd63d60802e8f0b29feb78c0eff040e142 |
| chip-reactions-390 | 7c9b5582b1c8eb95cecb0be552231dc4b09c59192e3c2a3e21fae793e4e9a1f4 |
| chip-shop-390 | 65c2bada40f27be7055cb6a45758f24a4c3196c4e31a9bd9b988e9173d4a41ec |
| chip-skills-390 | f5a74fb80388b89ee1c9e0a282903e1fb0727c33858477fa92c05b137f056776 |
| chip-skins-390 | b519d0a074b81b7ad3e6b8d208f3118bf9ce7ea7b3a12ee602e9abe0b01f53cd |
| chip-battles-390 | 411c9ea162b36214b65fbbc4fb2c0075dc75220c251826e6212c6ea45dc17537 |
| chip-mastery-390 | ccf8370a1a52cafd3cfd9b11732129a6a2cb83bc3216574026e835a31320a486 |

## 9. hygiene

- HEAD=5c0475b3de5a8194a0ddaae8ca9251d33d21cb6a 全程未变。
- TRACKED=0；git diff --check RC=0；业务 vue 零 --r120- 标记。
- auth 四路径 ABSENT：laiyipao/deploy/.env、.local.keys、remote-config.env、laiyipao/server/.env；无 pem/key。
- 自启 job 全回收：H5 server、主 driver、键盘 driver 均 job_kill。
- 产出全 UNTRACKED：报告与证据目录均新增未跟踪；零真值（占位令牌与回环属允许形状）。

## 10. 观察项与教训

- OBS-1：rank 页合成夹具 leaderboard 缺 score 显示 undefined，属 QA 夹具问题，补 score 字段即可，非前端缺陷。
- OBS-2：真 Tab 合成事件探针不稳，以 tabIndex=-1 + role=null + enterChanged=false 为决定性证据，不冒充真键盘 PASS。
- 教训①：同 class 复用控件须逐页核查，筛选 chip 散布 10 页且 R100 侦察提过但未立案——同维度不等于同一控件类。
- 教训②：agent-browser eval 输出双层 JSON 需两次 JSON.parse；探针内避免 NamedNodeMap 直接 call（曾报 TypeError，改用 getAttribute/hasAttribute 后重跑）。
- 教训③：文件读写一律走 OPS，shell 仅用于启动 server、只读哈希与 git 检查；一次 ops_load_sdk 最多 5 名。