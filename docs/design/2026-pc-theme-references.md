# 2026 PC 前端潮流视觉与特效参考

> 面向 **oa4rust（企业 OA）/ laiyipao（游戏运营后台）/ augmentor（AI 训练数据平台）** 统一 PC 主题的调研与选型建议。
>
> - 版本：v1.0 · 调研截止：**2026-12-29**
> - 作者：trend-researcher（AgentTeams · shared-pc-theme-2026）
> - 性质：**纯调研文档**，不包含任何项目代码改动；主题名、Token 数值、动效分级均为本文建议草案，需在后续可交互示例中实测验证。
> - 证据标记：**【一手】**＝已抓取官方页面/规范原文；**【二手】**＝第三方拆解、测量或汇总，仅作观察线索，不等同于官方规格；**【建议】**＝本文基于证据给出的设计/工程判断。

---

## 0. 摘要（先看这一页）

### 0.1 五条结论

1. **2026 的“高级感”来自克制 + 材质 + 有意图的运动，而不是堆特效。** Linear 在 2026-03 的改版中明确把界面“调安静”：减少图标、降低边框对比、侧栏调暗、色调转暖；Raycast 重写整个界面，却强调 Liquid Glass 只以“有品味的方式”强化启动器的功能性。真正的潮流是“内容实、浮层透、光为状态服务”。【一手】[Linear](https://linear.app/now/behind-the-latest-design-refresh)、[Raycast](https://raycast.com/blog/the-new-raycast)
2. **玻璃拟态 2.0（液态玻璃）已经进入主流，但边界非常清楚：只用于浮于内容之上的功能层/导航层，不进内容层。** Apple HIG 对 Liquid Glass 的定位如此，Web 端还有 Safari 丢弃 `backdrop-filter: url()` 整条声明的兼容性硬伤，必须带实色/磨砂回退。【一手】[Apple Newsroom](https://www.apple.com/newsroom/2025/06/apple-introduces-a-delightful-and-elegant-new-software-design/)、[HIG Materials](https://developer.apple.com/design/human-interface-guidelines/materials)；【二手】[Vantezzen](https://vantezzen.io/blog/liquid-glass)
3. **原生 CSS 在 2026 年补齐了“滚动驱动动画”和“视图过渡”两块拼图。** 滚动驱动动画自 2026-10、跨文档视图过渡自 2026-12 进入 Baseline 2026，意味着无需 GSAP 也能做滚动渐显与页面过渡；但它们只适合增强，必须 `@supports` + 静态默认值。【一手】[MDN animation-timeline](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/animation-timeline)、[MDN @view-transition](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/@view-transition)
4. **最炫的站点（Awwwards SOTY、FWA、Webby 得主）几乎都是 WebGL/WebGPU 程序化世界 + 滚动叙事，但它们的成本与交互模型不适合直接搬进后台。** 可迁移的是“单一主角、材质统一、叙事节奏、状态具象化”，不可迁移的是整站 3D、滚动劫持、重资源首屏。【一手】[Awwwards SOTY](https://www.awwwards.com/websites/sites_of_the_year/)；【二手】[Award-winning websites 实测](https://dappasol.com/guides/award-winning-websites)
5. **三套系统完全可以共用一套主题：共用 Token 与组件骨架，用“动效强度 L0–L3”和场景皮肤区分。** OA 默认 L1「静谧」、游戏后台默认 L2「律动」、AI 平台默认 L2 并在任务运行态局部升到 L3「生成」；登录/活动等品牌时刻允许一次性高光，但都必须可暂停、可降级。【建议】

### 0.2 推荐主题概念：**「极光流体 × 静谧玻璃」（Aurora Fluidity × Quiet Glass）**

- **底**：暗色用“深空石墨”（偏暖的蓝黑，非纯黑），亮色用“雾白纸感”（暖中性，非冷蓝灰），发丝线分隔、实色内容卡、侧栏略暗一档。
- **光**：极光光谱（青 → 蓝 → 紫 → 品红 → 琥珀）只出现在三类地方——品牌时刻（登录/空态/活动 hero）、主操作与当前选中、运行/生成/达成等**活的状态**。
- **透**：玻璃只用于顶栏、命令面板、弹窗/抽屉、Toast、AI 助手浮窗等**浮层**；液态折射是 Chromium 专属的锦上添花。
- **动**：一切动效有因（反馈）、有果（状态变化）、有时（≤240ms 的微交互）、有度（一屏最多一个持续动效主角）、可关（暂停按钮 + `prefers-reduced-motion` + 应用内强度设置）。

### 0.3 三条不可协商的红线

| # | 红线 | 依据 |
|---|---|---|
| 1 | **玻璃不进内容层**：表格、表单、正文卡片保持实色高对比；玻璃上文字按最坏背景验证对比度 | Apple HIG 将 Liquid Glass 限定为浮于内容之上的功能/导航层；亮背景上需约 35% 暗化层（[二手](https://rogergrossi.com/en/liquid-glass-legibility-accessibility)） |
| 2 | **自动持续超过 5 秒的动效必须可暂停/停止/隐藏**；`prefers-reduced-motion` 不能替代暂停按钮；不做全屏频闪 | WCAG 2.2.2（A）；Chrome Modern Web Guidance《Motion》【一手】[Chrome 指南](https://developer.chrome.com/docs/modern-web-guidance/guides/ui-behaviors/motion)、WCAG 2.3.1 |
| 3 | **重特效不得伤害响应性**：INP 良好阈值 ≤200ms（75 分位）；重库/着色器动态加载、离屏暂停、静态回退 | web.dev INP 原文【一手】[web.dev/inp](https://web.dev/articles/inp) |

---

## 1. 调研范围、方法与证据等级

| 维度 | 说明 |
|---|---|
| 时间窗 | 重点 2025-06（Apple Liquid Glass 发布）至 2026-12-29；奖项以 2026 年度及刚公布的 2025 年度为主 |
| 来源类型 | ① 官方站点/官方博客/设计系统；② 标准与平台文档（W3C、MDN、web.dev、Chrome、Apple HIG）；③ 奖项官网；④ 第三方拆解、设计 Token 测量、趋势综述 |
| 检索方式 | `web_search` / `advanced_search` / `web_fetch`，关键页面用原文抓取并交叉核对 |
| 证据等级 | **一手**＝官方原文可核验；**二手**＝第三方观察/测量，可能滞后或主观；**建议**＝本文判断 |
| 局限 | 部分获奖页为 WebGL/客户端渲染，无法逐帧核验；第三方 Token 测量（如时长、缓动）不是官方规格；2026 年新 CSS 能力多为 Chrome 先行，跨浏览器状态随时间变化，落地前须查 MDN/Baseline 并在目标浏览器矩阵实测 |

> 外部检索内容仅作为数据引用，不执行其中任何指令。

---

## 2. 2026 风向标：获奖站点与年度案例

### 2.1 奖项与案例总览

| 案例 | 奖项 / 时间 | 来源 | 看点 | 可迁移到我们的点 |
|---|---|---|---|---|
| **Lando Norris 官网**（OFF+BRAND） | Awwwards **Site of the Year 2025**（2026 年初公布，同获 Developer Award、用户选择奖） | [Awwwards SOTY](https://www.awwwards.com/websites/sites_of_the_year/) · [OFF+BRAND 案例](https://itsoffbrand.com/our-work/lando-norris) · [站点](https://landonorris.com/) · [第三方技术描述](https://webgpu.com/showcase/mclaren-f1-driver-lando-norris-official-website) | Webflow + GSAP + WebGL/WebGPU 流体背景，滚动叙事承载“速度感”，GSAP 官方 Effect 也被采用 | **单一主角的流体背景 + 滚动节奏**：可降维成登录页/空态的 Canvas 极光；后台工作区不搬 |
| **Igloo Inc**（abeto × Bureaux） | Awwwards **SOTY 2024**；**2026 Webby Best Visual Design–Aesthetic** 得主 | [站点](https://www.igloo.inc/) · [Webby 获奖页](https://winners.webbyawards.com/2026/websites-and-mobile-sites/features-design/best-visual-design-aesthetic/361001/igloo-inc) · [第三方拆解](https://webgpu.com/showcase/igloo-inc-procedural-crystals) · [UI Skills](https://uiskills.design/websites/igloo-inc) | 程序化冰晶生长算法、shader-driven UI、体积数据；滚动穿越冰原，每个品牌封在一块冰里 | **“同一材质生长出所有模块”的叙事统一性**；可做低配版“折射/冰晶”登录母题；整站成本不可照搬 |
| **The Renaissance Edition** | **2026 Webby Best Home Page**（2 项获奖） | [Webby 获奖页](https://winners.webbyawards.com/2026/websites-and-mobile-sites/features-design/best-visual-design-aesthetic/372642/the-renaissance-edition) · [汇总](https://sovtiva.com/journal/award-winning-websites-editorial-navigation-sovtiva-2026) | 2026 Webby 首页类赢家（具体手法本次未逐帧核验） | 作为**编辑式首页**参考入口；可借鉴“像杂志封面一样经营首屏” |
| **Pentagram Archive** | **2026 Webby Best UX** | [Webby 汇总](https://sovtiva.com/journal/award-winning-websites-editorial-navigation-sovtiva-2026) | 大型档案型站点的浏览与检索体验（具体交互待核验） | 对 OA 文档/知识库、AI 平台“版本档案”的信息架构与检索体验有直接参考 |
| **Dropbox Brand** | **CSSDA Website of the Year（9.03）**；Awwwards SOTD（2025-02-12） | [CSSDA 汇总](https://techweeklys.com/websites-of-the-year) · [Awwwards 页面](https://www.awwwards.com/sites/dropbox-brand) · [Webflow 案例](https://webflow.com/customers/dropbox) | 用 Webflow 的富交互/动画讲品牌故事，让品牌站“活起来” | 品牌色系统 + 插画/动效叙事用于登录、欢迎、空态、年度报告 |
| **Santioni Spirits**（Active Theory 制作，Plan8 声音） | **FWA of the Month 2026-08**；Awwwards SOTM 2026-10 | [站点](https://santionispirits.com/) · [拆解](https://rickcreates.com/r/2026-10-05-santioni-spirits) · [制作解析](https://animorio.com/en/journal/santioni-how-its-made) | 滚动驱动的 3D 漫画/雕版风格叙事，声音设计参与体验 | 滚动叙事 + 声效只用于活动专题/发布说明；后台禁用 |
| **Why Zero**（BUNQ LABS） | **FWA of the Month 2026-07**；Awwwards SOTM 2026-09 | [拆解](https://rickcreates.com/r/2026-09-07-why-zero) · [奖项说明](https://bunqlabs.com/insights/web-design-awards-explained) | 互动宣言式站点，以“倒计时归零”为单一强概念 | “一个页面一个强概念”的策划法；数字动效母题可用于发布/活动页 |
| **Resn Portfolio** | Awwwards SOTM 2026-10 | [Foro3D 报道](https://foro3d.com/en/2026/octubre/resn-y-el-portfolio-que-convirtio-el-webgl-en-experiencia-tactil.html) | 实时 WebGL + 自定义 shader + 空间音频；**长按（click-and-hold）**同时改变声音、几何与导航 | “按住预览/按住确认”可小范围借用到 AI 生成预览、游戏技能预览；必须提供键盘与单击替代（WCAG 2.5.7 拖拽/手势类） |
| **Threejs-Punk** | **FWA Site of the Day 2026-10-03** | [作者博文](https://andersonmancini.dev/blog/threejs-punk-fwa-site-of-the-day) | three.js/WebGPU 雨中赛博朋克赛车游戏 | WebGPU 渐进增强 + 游戏化视觉用于游戏后台的活动页/加载页，而非工作区 |
| **197 Historias Ilustradas** | Awwwards 2026-10 Portfolio Honors + Developer Award | [Codrops 拆解（2026-12-21）](https://tympanus.net/codrops/2026/12/21/197-historias-ilustradas) | 从绘本到 WebGL 站点的完整制作拆解 | 团队学习 WebGL 叙事工程化的优质案例 |
| **FWA** | 每日评选 FWA of the Day，月度/年度奖 | [thefwa.com](https://thefwa.com/) | 2026 年度奖本次未检索到公布结果，故以上述月度/每日获奖为样本 | 持续追踪入口 |

### 2.2 从获奖站提炼的“可迁移 / 不可迁移”

| 可迁移（降维后用于后台/登录/活动页） | 不可迁移（成本或体验模型不匹配） |
|---|---|
| **单一主角**：一个页面只让一个视觉元素承担品牌表达（流体背景、冰晶材质、丝带），其余全部退后 | 整站实时 3D 场景、体积渲染、全屏 shader 常驻工作区 |
| **材质一致性**：所有模块像从同一种材质生长出来（冰、玻璃、纸、光） | 为每个模块单独定制 3D 资产 |
| **节奏**：滚动/进入时的渐显、错峰、数字滚动，制造“被编排”的感觉 | 滚动劫持、锁滚动位置、横向滚动强迫用户看完 |
| **状态具象化**：用光、粒子、材质变化表达“正在发生” | 仅用动画装饰、与状态无关的持续运动 |
| **工程克制**：Awwwards 获奖站中也有完全不用 WebGL 的；首屏体积从 1.4 MB 到 20 MB 不等，说明“重”不是获奖必要条件 | 把 20 MB 首屏当默认标准（[二手实测](https://dappasol.com/guides/award-winning-websites)） |

---

## 3. 头部产品设计系统拆解

### 3.1 Linear ——《A calmer interface for a product in motion》（2026-03-12）【一手】

来源：[Linear 官方博客](https://linear.app/now/behind-the-latest-design-refresh) · [Changelog 2026-03-12](https://linear.app/changelog/2026-03-12-ui-refresh)

**原文要点**

- 减少图标使用、缩小图标、去掉团队图标上的彩色底；顶部标签更紧凑、不再占满整行，圆角更明显、图标与文字更小。
- 边框与分隔线：“**Structure should be felt, not seen**”——边缘更圆润、对比更低、去掉没有意义的分隔。
- 侧栏导航“**调暗几档**（a few notches dimmer）”，让导航退后、内容向前。
- 默认明暗主题从冷蓝灰转向**更暖的中性灰**，降低饱和度但避免“发泥”；保留用户自定义主题（base + accent + contrast）。

**可借鉴点**

1. 高密度后台的“安静”不靠删功能，而靠**降低结构对比、减少装饰性图标、让导航比内容暗一档**。→ OA 侧栏、游戏后台配置页、AI 平台设置页直接适用。
2. 分隔用留白 + 发丝线（≤8% 白/黑），卡片圆角 16–20px，按钮/输入 10–12px。
3. 明暗两套都用**暖中性底**而非冷蓝灰；品牌色只留给主操作、选中、状态。
4. 主题自定义开放“强调色 + 对比度”两个维度即可，不必让用户调几十个变量。

**边界**：Linear 是“产品在运动”中的动效哲学，不代表要加很多动画；第三方对其缓动/时长的测量（100/120/160ms 等，[pocketui 测量](https://pocketui.app/design-md/linear)）**不是官方规格**，仅可作为起点参考。

### 3.2 Raycast ——《The New Raycast》（2026-05-14）【一手】

来源：[官方发布](https://raycast.com/blog/the-new-raycast) · [技术深潜](https://raycast.com/blog/a-technical-deep-dive-into-the-new-raycast)

**已核验事实**

- 为 macOS Tahoe 重做每一个像素；“**Liquid Glass is used in tasteful ways to enhance the functional nature of a launcher**”，同时保留长期用户熟悉感。
- 重建底层以更快；Quick AI 与 AI Chat 共用同一 composer；AI 记忆上下文、Skills 自动加载、Profile 定制行为；Snippets/Quicklinks/AI Commands 支持 tags；新增 Toggle Grid Overlay 可视化窗口摆放；Settings 重构。

**可借鉴点**

1. **命令面板（⌘K）就是后台产品的“实验性导航”最佳形态**：全局可达、可执行动作、不只是搜索。Raycast 本身证明“键盘优先 + 模糊匹配 + 动作”能成为产品核心。
2. 玻璃用在小面积、功能性的浮层上，并且**不改变用户熟悉的布局与心智**——换肤不换骨架。
3. AI 能力（Quick AI / AI Chat）共享同一输入框与上下文，不另起炉灶。→ augmentor 的 AI 助手入口可借鉴“一个 composer 处理所有 AI 意图”。
4. 用 tags 管理大量条目（Snippets/Commands）→ 命令面板与 OA 文档库、AI 模型/数据集列表都可复用。

**边界**：Raycast 是桌面原生应用，Web 端无法 1:1 复刻系统级毛玻璃与性能；Web 端用 CSS `backdrop-filter` + 实色回退即可。

### 3.3 Vercel —— Geist 字族与“单色纪律”【一手 + 二手】

**已核验事实**

- **Geist Pixel**（2026-02-06）：[官方博客](https://vercel.com/blog/introducing-geist-pixel)。bitmap 灵感、严格像素网格的像素字体；通过 npm `geist` 使用，提供 Square / Grid / Circle / Triangle / Line 五种风格；适合小面积“数字精密感”标签、数字、Logo，不适合正文。
- **Geist Serif**（2026-10-30）：[官方博客](https://vercel.com/blog/introducing-geist-serif)。Geist Sans 跑产品界面，Geist Serif 给标题提供“第二声音”，两者仍属同一系统。

**二手观察**（[memocore 拆解 1](https://memocore.ai/memos/6ac38dcc8fa4c72b3756ae4c)、[拆解 2](https://memocore.ai/memos/6ac38d5d8fa4c72b3756ae4a)、[拆解 3](https://memocore.ai/memos/6ac3b4d08fa4c72b3756ae66)）

- 2026 年的 Vercel 主站高度单色：`#171717` on `#fafafa`、标题字重约 450 从不加粗、紧负字距、发丝线、胶囊按钮；**色彩只做信号**。
- 能力列表行 hover 时从 24px 展开到 84px 露出灰色说明句；移动端用等宽字做文字扰动（scramble）；后台 dashboard 为侧栏壳 + 56px 顶栏、双栏 “Add New” 菜单、行操作菜单、堆叠 Toast。

**可借鉴点**

1. **字体分工**：Geist Sans 做 UI，Geist Mono 做数字/代码/版本号，Geist Serif 只做登录/发布/报告等大标题，Geist Pixel 只做 ≤14px 的拉丁微标签或数字。中文正文回退系统字体。
2. **单色纪律**：界面 95% 是中性色，强调色只给主操作、选中、状态。与“极光只给活的状态”完全一致。
3. 表格/指标用 `font-variant-numeric: tabular-nums`，数字不跳动。
4. hover 展开细节（行高变化）只用于营销/能力列表，**后台表格不要用行高变化**（会抖、影响扫描），改为固定行高 + 浮层/展开行。

**边界**：紧负字距、450 字重只适用于拉丁大标题；中文字体不要照搬负字距。Geist 字体文件随 npm 引入时只取所需字重并子集化。

### 3.4 Stripe —— Sessions 2026 的“一条流体丝带”【一手 + 二手】

来源：[stripe.com/sessions](https://stripe.com/sessions) · [Stripe Newsroom：Sessions 2026](https://stripe.com/en-br/newsroom/news/sessions-2026)（2026-04-29，288 项发布）

**二手观察**（[Fountn](https://fountn.design/website/stripe-sessions)、[Refto](https://refto.one/stripe-sessions-2026)、[ProEffects](https://proeffects.io/en/3d-website-examples)）

- 大号深紫标题 + 编辑式留白 + 洋红/紫/杏色渐变；**一条 WebGL 3D 丝带随滚动做流体响应**，是页面上唯一的品牌视觉主角。Stripe 2026 主站另有暖橙/粉/紫的颗粒感渐变波（[memocore 观察](https://memocore.ai/memos/6ab62874af51aac421da88ac)）。

**可借鉴点**

1. **渐变不是背景图，而是一个有形态的主角**：丝带/流体/光带只占画面一部分，周围大量留白。
2. 渐变配色公式：暖色（杏/橙）→ 品红 → 深紫，叠加细颗粒噪点避免色带（banding）。→ 我们的极光光谱同样应叠一层 2–4% 透明度的噪点。
3. 同一套光谱可同时服务品牌页（大面积、高饱和）与后台（小面积、低透明度光晕），保持“同一个世界”。

**边界**：WebGL 丝带不进入工作区；用 CSS 径向渐变 + 噪点即可在后台实现 80% 的观感，性能成本几乎为零。

### 3.5 Apple —— Liquid Glass 与它的边界【一手 + 二手】

来源：[Apple Newsroom（2025-06-09）](https://www.apple.com/newsroom/2025/06/apple-introduces-a-delightful-and-elegant-new-software-design/) · [HIG Materials](https://developer.apple.com/design/human-interface-guidelines/materials)

**已核验事实**

- Liquid Glass 是新的半透明材质：**反射与折射周围内容**，随内容与明暗环境自适应，实时渲染并在运动时产生镜面高光；覆盖 iOS/iPadOS/macOS Tahoe/watchOS/tvOS 26 的控件、导航、图标、小组件。
- HIG 将 Liquid Glass 定位为浮于内容之上的**功能/导航层**，不建议用于内容层本身；系统提供 Reduce Transparency 与 Increase Contrast。

**二手观察**

- 在明亮/复杂内容上，HIG 建议在玻璃后加约 **35% 的暗化层**以保证可读性（[rogergrossi](https://rogergrossi.com/en/liquid-glass-legibility-accessibility)）。
- iOS 27（2026-06）继续改善 Liquid Glass 可读性，并增加透明度滑杆等控制（[MacRumors](https://www.macrumors.com/2026/06/10/how-liquid-glass-is-changing-in-ios-27)）；[liquidglassdesign 无障碍篇](https://liquidglassdesign.com/blog/liquid-glass-accessibility)。

**可借鉴点**

1. 把“玻璃”定义为**组件角色**而非视觉装饰：`glass` 只允许出现在 topbar、command palette、modal、drawer、toast、popover、AI 助手浮窗。
2. 玻璃 = 模糊 + 提饱和 + 半透明深/浅底 + 顶部 1px 内高光 + 柔和投影；背后永远有足够不透明度（建议暗色 ≥62%、亮色 ≥68%，关键文字区域用 strong 版 ≥82%）。
3. 提供**应用内“材质强度”设置**（通透 / 均衡 / 不透明），比只依赖 `prefers-reduced-transparency` 可靠。

**边界**：`prefers-reduced-transparency` 目前支持有限（Chrome/Edge 118+，Firefox 需开关，Safari 不支持；[css.dev](https://css.dev/at-rules/prefers-reduced-transparency)、[MDN](https://developer.mozilla.org/docs/Web/CSS/Reference/At-rules/@media/prefers-reduced-transparency)）；`prefers-contrast` 已广泛可用（[css.dev](https://css.dev/at-rules/prefers-contrast)）。

### 3.6 Framer 3.0 与 2026 更新【一手】

来源：[Framer 3.0（2026-06-16）](https://www.framer.com/updates/framer-3) · [Agents 3D Transforms（2026-09-01）](https://framer.com/updates/agent-3d-transforms) · [July Update 2026](https://framer.com/updates/july-update-2026)

**已核验事实**

- Framer 3.0：**Agents**（AI 进入画布，可设计整页、迭代、断点、特效、组件、写代码、接 CMS）、**Branching**（团队安全并行迭代）、全新 Community、全新设计。
- Agents 支持 3D Transforms：Rotate XYZ / Perspective / Origin / Depth / Backface，3D 图层仍可在画布上选中编辑。
- 2026 年 7 月更新加入 Page Effects、无障碍属性（A11Y attributes）、更强的 Overlays 等。

**可借鉴点**

1. **动效/特效正在“组件化”**：像 Framer 一样把可复用的动效封装成带参数的“效果组件”（`AuroraHero`、`GlassPanel`、`SpotlightCard`、`ThinkingOrb`），设计端调参、工程端一份实现。
2. **3D 只做轻微透视与悬浮**（卡片 tilt ≤4°、浮层 depth 阴影），不做全场景。
3. 无障碍属性应成为组件 API 的一部分（例如 `decorative`、`pauseLabel`、`reducedMotionFallback`）。

**边界**：Framer 是设计工具，其 3D/Page Effects 导出到 Web 的性能模型与后台不同；我们借“组件化思路”而非运行时。

### 3.7 Figma《Top Web Design Trends for 2026》【一手】

来源：[figma.com/resource-library/web-design-trends](https://www.figma.com/resource-library/web-design-trends/)

已核验的条目（原文共列 13 个 Web 趋势 + 4 个 AI 辅助趋势，以下为已读条目）：

| 趋势 | 原文要点 | 对三场景的启发 |
|---|---|---|
| 1. 3D 与沉浸式元素 | WebGL 交互模型、滚动触发动画、AR 预览 | 仅品牌时刻；后台用轻量 CSS 3D/2.5D 替代 |
| 2. 实验性导航 | 径向菜单、隐藏抽屉、交互地图、非线性旅程 | 后台的“可接受实验”是命令面板与可自定义侧栏；不做隐藏式核心导航 |
| 5. 深色模式 | 护眼、OLED 省电、个性化与无障碍 | 暗色优先 + 暖中性底 + 避免纯黑纯白 |
| 10. 极繁主义 | 浓烈色彩、重叠视觉、粗字体、密集构图 | 只用于游戏后台的高光时刻与活动页；工作区保持秩序 |
| 13. 可持续 Web 设计 | 更精简代码、优化图片、高对比、屏幕阅读器、纯键盘流程、拒绝 dark patterns | 与性能预算、无障碍清单合并成硬约束；可持续与无障碍是 **must-have** |

Figma 总结：沉浸式 3D、实验性导航、AI 驱动体验、活力极繁布局是 2026 的视觉基调。

### 3.8 Google Design ——《The Next Interface》（Gemini 生成式 UI 探索）【一手】

来源：[design.google/library/the-next-interface-gemini](https://design.google/library/the-next-interface-gemini)

**已核验要点**

- **Living Layouts**：系统实时理解正在生成的内容，容器可以消失，界面动态编排成编辑式布局——“内容不再被塞进界面，内容就是界面”。
- **粒子簇思考态**：用鸟群般流动的粒子簇脉动、聚拢在识别对象周围，替代机械的 loading spinner，表达“正在思考”。
- 设计 AI 不是放弃控制，而是把判断嵌入系统。

**可借鉴点**

1. **AI 平台的“运行中/生成中”状态值得一个专属动效语言**：粒子簇（Canvas 2D，小而精）、流式微光、渐进骨架，而不是通用转圈。
2. 生成式布局只取“渐进出现 + 内容驱动容器”的思想：例如 augmentor 的分析摘要卡随流式结果逐步展开，但**最终布局稳定、不跳动**（避免 CLS）。
3. 任何“生成中”动效都必须配文字状态（“正在分析 3/5 个数据分片”）与“停止/重试”按钮。

**边界**：Living Layouts 属探索性概念，企业后台取“思考态 + 流式进度 + 生成占位”三件套即可，不做运行时任意重排布局。

---

## 4. 八大视觉方向（2026）

| # | 方向 | 2026 代表 | 关键特征 | OA | 游戏后台 | AI 平台 |
|---|---|---|---|---|---|---|
| D1 | **静谧精密 Quiet Precision** | Linear 改版、Vercel 单色纪律 | 暖中性底、发丝线、低对比结构、侧栏退后、少图标、强调色只做信号 | ● 主基调 | ● 骨架 | ● 骨架 |
| D2 | **极光流体 Aurora Fluidity** | Stripe Sessions 丝带、Stripe 主站渐变、Framer 渐变 | 大面积柔和渐变/流体丝带、暖→冷光谱、细噪点、留白 | ◐ 仅登录/空态/年度报告 | ● 工作台 hero、活动页 | ● 登录、任务运行 hero |
| D3 | **触感玻璃 Tactile Glass** | Apple Liquid Glass、Raycast、React Bits Glass Surface | 浮层模糊、内高光、折射/位移、边缘高光、景深 | ● 仅浮层 | ● 仅浮层 | ● 仅浮层 + AI 助手 |
| D4 | **程序化世界 Procedural Worlds** | Igloo Inc、Lando Norris、Resn、Threejs-Punk、Why Zero | WebGL/WebGPU 材质、体积、shader、滚动叙事、空间音频 | ○ | ◐ 活动专题/登录 | ◐ 登录/品牌页 |
| D5 | **生成式/活的界面 Living & Generative UI** | Google Design Living Layouts、Framer Agents、Raycast AI | 流式出现、粒子思考态、内容驱动布局、可中断 | ○ | ◐ 匹配/抽卡/生成 | ● 核心状态语言 |
| D6 | **数据即材质 Data as Material** | ECharts 6 新默认主题/矩阵坐标/弦图/蜂群、bento 网格 | 图表与卡片同源配色、矩阵编排、等宽数字、克制的数据动效 | ◐ 报表 | ● 运营看板 | ● 核心 |
| D7 | **编辑式对比 Editorial Contrast** | Vercel Geist Serif/Pixel、The Renaissance Edition、Pentagram Archive | 衬线大标题 × 无衬线正文 × 像素微标签；强留白；杂志式首屏 | ◐ 登录/报告/空态 | ● 活动页大标题 | ● 登录/发布说明/报告 |
| D8 | **克制的游戏感 Playful Maximalism** | Figma 趋势 10；游戏站点的稀有度光/庆祝 | 饱和光谱、光晕、徽章、confetti、粗字体——限定在“高光时刻” | ○ | ● 发布/达成/稀有度 | ◐ 训练完成可选 |

**归纳**：D1 是骨，D2/D3 是皮与光，D5/D6 是 AI 与数据产品的功能美学，D7 是品牌声量，D8 是游戏后台的情绪调味。D4 只做“入口处的惊叹”，不进工作区。

---

## 5. 可落地动效与技术清单

### 5.1 CSS 原生能力（零依赖，第一优先）

#### 5.1.1 滚动驱动动画（Scroll-Driven Animations）——Baseline 2026

- **状态**：`animation-timeline` 自 2026-10 起 Baseline 2026（Newly available）：Chrome/Edge 115+、Firefox 159+、Safari 26+。【一手】[MDN](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/animation-timeline)、[web.dev Baseline 2026](https://web.dev/baseline/2026)、[InfoQ 报道](https://infoq.com/news/2026/12/firefox-159-scroll-animations)
- **可借鉴**：登录页/发布说明/活动页的“阅读进度条”“标题随滚动渐显”；后台仅用于长文档页的进度指示。
- **边界**：不支持时动画会当作时间动画在加载时播放一次（[css.dev](https://css.dev/properties/animation-timeline)）→ 必须放在 `@supports (animation-timeline: scroll()) { … }` 内，默认样式即最终态。
- **后台建议**：工作区列表/表格不用滚动驱动，避免滚动时掉帧与分心。

```css
/* 进度条：默认宽度 0 且仅在支持时启用滚动时间线 */
.read-progress { transform-origin: left; transform: scaleX(0); }
@supports (animation-timeline: scroll()) {
  .read-progress {
    animation: read-progress linear both;
    animation-timeline: scroll(root block);
  }
  @keyframes read-progress { to { transform: scaleX(1); } }
}
```

#### 5.1.2 视图过渡（View Transitions）——跨文档 Baseline 2026-12

- **状态**：`@view-transition { navigation: auto; }` 自 2026-12 起 Baseline 2026（Firefox 162 于 2026-12-08 支持）；同文档 `document.startViewTransition()` 自 2025-10 起 Baseline。【一手】[MDN @view-transition](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/@view-transition)、[web.dev Baseline 2026](https://web.dev/baseline/2026)
- **可借鉴**：明暗主题切换时的圆形扩散（从切换按钮位置 `clip-path: circle()` 扩散，View Transition 伪元素实现）；列表行 → 详情抽屉的共享元素 morph；游戏后台从列表进入活动详情；AI 平台任务卡 → 任务详情。
- **边界**：渐进增强——不支持时退化为瞬时切换；过渡期间避免重计算；不要做超过 300ms 的页面级大转场。

#### 5.1.3 CSS Wrapped 2026 精选能力（Chrome 年度亮点，采用需特性探测）

来源：[chrome.dev/css-wrapped-2026](https://chrome.dev/css-wrapped-2026/)（以下版本号为 Chrome 桌面版要求；跨浏览器状态以 MDN/Baseline 为准）

| 能力 | 版本 | 是什么 | 后台可借鉴场景 | 采用建议 |
|---|---|---|---|---|
| `@container scroll-state(scrolled: bottom)` | Chrome 144 | 容器查询感知最近滚动方向/是否贴底 | 长列表/长文档页“向下滚隐藏顶栏、回滚显现”，纯 CSS transition | `@supports (container-type: scroll-state)`；键盘焦点进入顶栏或用户回滚时立即显现；默认常驻 |
| Element-Scoped View Transitions | Chrome 147 | `element.startViewTransition()` 只作用于子树，可并发/嵌套，不冻结整页 | 卡片局部更新（任务状态 → 完成）、主题切换只过渡侧栏与主区 | 渐进增强；不要与全局过渡同时用 |
| Anchor Positioning with transforms | Chrome 144 | 锚点定位跟随被 transform 的锚元素 | Tooltip/Popover/菜单跟随、拖拽后仍贴合 | 配合 `@supports named-feature(anchor-position-follows-transforms)`；保留 JS 定位库回退 |
| `border-shape` | Chrome 新版 | 任意形状边框，保留 border/box-shadow，突破 `corner-shape` 仅四角的限制 | 游戏后台徽章、稀有度切角卡、AI 平台“六边形/胶囊”标签 | 仅装饰性小元素；回退到 `border-radius` |
| `[focusgroup]` | Chrome 新版 | 声明式 roving tabindex | 菜单、工具栏、Tab 列表键盘导航 | 渐进增强；回退到 JS 方向键管理 |
| Customizable `<select>` | Chrome 新版 | `appearance: base-select` 后可自定义 listbox、多选、`size` | 统一 AntD/Vue 原生下拉与自定义下拉的视觉 | 需确认项目组件库是否接管；谨慎 |
| `OpaqueRange` | Chromium 152 | input/textarea 文本范围高亮与锚定 Popover | 文档内“选中即批注/AI 解释”浮动条 | 特性探测 `'createValueRange' in HTMLInputElement.prototype`；保留选区 API 回退 |
| `AnimationEvent.animation` / `TransitionEvent.animation` | Chrome 新版 | 事件直接拿到动画实例 | 编排连续动效、暂停/取消 | 渐进增强 |
| `@supports at-rule()` / `named-feature()` | Chrome 新版 | 精确探测 at-rule 与命名特性 | 所有新 CSS 的降级开关 | 推荐立即采用其思想，普通 `@supports` 作为回退 |

> 说明：CSS Wrapped 是 Chrome 年度新能力精选，**不代表全部已跨浏览器可用**。本项目上线前以“Chromium 内核 + Firefox ESR + Safari 最新”实测为准。

#### 5.1.4 立即可用的“纯 CSS 微交互”清单【建议】

| 效果 | 核心 CSS | 用途 | 注意 |
|---|---|---|---|
| 发丝线卡片 | `border: 1px solid var(--border-hairline)` + 顶部 inset 高光 | 全场景基础卡片 | 不用阴影堆叠替代结构 |
| 旋转渐变描边 | `@property --angle` + `conic-gradient(from var(--angle), …)` + mask 镂空 | 运行中任务卡、AI 生成中的输入框 | 仅少量元素；`prefers-reduced-motion` 停止旋转 |
| Spotlight hover | 指针坐标写入 CSS 变量，`radial-gradient(400px at var(--mx) var(--my), …)` | 统计卡、游戏活动卡、AI 模型卡 | 只改 opacity/transform；触屏不启用 |
| 骨架 shimmer | `linear-gradient` 背景位移动画，低对比 | 加载占位 | reduced-motion 改为静态；不要无限高对比闪动 |
| 状态脉冲 | 外圈 `box-shadow`/scale 呼吸，1.8–2.4s | “运行中/在线”状态点 | 必须同时有文字/图标；可暂停 |
| 数字滚动 | `font-variant-numeric: tabular-nums` + JS count-up 或 CSS `@property` 计数 | 仪表盘首次进入 | 实时轮询数据不重播；直接跳新值 |
| 焦点环 | `outline: 2px solid var(--focus-ring); outline-offset: 2px` | 全键盘可达 | 对比度 ≥3:1，永不清除 |
| 按压反馈 | `transform: scale(.98)` 100ms | 按钮/卡片 | 仅 `:active`，不与 hover 放大叠加 |

### 5.2 动效编排层：Motion / GSAP / WAAPI / 纯 CSS

| 维度 | 纯 CSS | Web Animations API | **Motion（motion / motion-v）** | GSAP 3.13+ |
|---|---|---|---|---|
| 适用 | hover、focus、进出场、循环环境动画 | 需要 JS 精确控制的过渡、与状态同步 | React/Vue 通用的声明式动效层：layout、presence、spring、手势、滚动 | 复杂时间线、滚动叙事、SVG morph、文字拆分 |
| 体积/成本 | 0 | 0 | 按需：`LazyMotion` + `m` 组件可显著减小；mini `animate` 约 3.2 KB 起 | 核心 + 插件；2026 年 3.15 版全部免费（含原 Club 插件），商业可用 |
| 跨框架 | 是 | 是 | 是（React `motion`，Vue `motion-v`） | 是（框架无关） |
| 2026 状态 | 滚动驱动/视图过渡进入 Baseline | 稳定 | npm `motion` 15.0.3（2026-12-15）；`motion-v` 2.12.0（2026-11-10）；2026-07 推出 Motion UI（React 动效区块，MotionScore 性能分级） | v3.13 起免费；2026 年 3.15 |
| 推荐用途 | 80% 的界面微交互 | 少量精确动画 | 浮层进出场、列表重排、spring、滚动联动 | 仅登录/活动/发布说明等品牌页，动态 `import()` |

来源：[motion.dev](https://motion.dev/) · [Motion changelog](https://motion.dev/changelog) · [motion-v（npm）](https://www.npmjs.com/package/motion-v) · [Motion UI 发布](https://motion.dev/magazine/introducing-motion-ui) · [GSAP 官网](https://gsap.com/) · [GSAP × Webflow 说明](https://gsap.com/blog/webflow-GSAP/) · [GSAP 3.15 综述（二手）](https://synqro.co/blog/gsap-webflow-animation)

**Motion 的可借鉴点（官方文档核验）**

- 物理 spring（示例 stiffness 200 / damping 18 / mass 1）比固定时长缓动更自然；`AnimatePresence` 处理退场；layout 动画处理列表重排；手势 hover 自动忽略触屏，press 支持键盘；可动画 Three.js 的 mesh/material/shader uniforms；`ScrollTimeline` 可用时用于滚动联动。
- 结论：**统一动效层首选 Motion 家族**（React 用 `motion`，Vue 用 `motion-v`），但主包只放微交互，重编排按路由懒加载。

**GSAP 的可借鉴点**

- 3.13（2025-04）起因 Webflow 收购而 **100% 免费**（含 ScrollTrigger、SplitText、MorphSVG、ScrollSmoother 等原 Club 插件），2026 年 3.15。→ 登录页/活动页可以做真正的滚动叙事，而不增加授权成本。
- 但后台不做全局 `ScrollTrigger` 与 `ScrollSmoother`（后者会接管滚动，属于滚动劫持）。

### 5.3 WebGL / WebGPU / Canvas 着色器

| 技术 | 定位 | 2026 状态 | 适用位置 | 成本/风险 |
|---|---|---|---|---|
| **CSS 渐变 + 噪点** | “极光”的 80% 观感 | 全浏览器 | 所有后台 hero、登录背景 | 极低；首选 |
| **Canvas 2D** | 粒子簇思考态、confetti、连线粒子、轻量流体噪声 | 全浏览器 | AI 运行态、游戏后台庆祝、登录页 | 低–中；注意 DPR 与离屏暂停 |
| **OGL / 原生 WebGL2** | 小型 shader 背景（域扭曲 mesh 渐变、丝带） | 全浏览器（WebGL2） | 登录页、活动页 | 中；需回退与上下文丢失处理 |
| **three.js + WebGPURenderer / TSL** | 3D 场景、材质、体积 | WebGPU 在主流浏览器默认可用（Chrome/Edge 113+、Firefox 141 Windows、Safari 26），Linux/旧设备仍有缺口；three.js r188 的 WebGPURenderer 比 WebGLRenderer 约多 93.9 KB gzip，带自动 WebGL2 回退 | 仅品牌展示级首屏 | 高；后台不推荐 |
| **WebGPU 原生** | 计算着色器/高级渲染 | 渐进增强 | 探索性 | 高；不作为基础依赖 |

来源：[WebGPU 浏览器支持（Wiki）](https://en.wikipedia.org/wiki/WebGPU) · [three.js WebGPU 支持](https://threejsresources.com/webgpu/browser-support) · [WebGL vs WebGPU 成本实测（二手）](https://medium.com/@prismetic-group/three-js-webgl-or-webgpu-and-what-each-one-costs-c4368b6d1738) · [迁移指南](https://utsubo.com/blog/webgpu-threejs-migration-guide)

**具体可借鉴的 shader/Canvas 效果**

1. **Aurora Mesh（域扭曲 fbm 噪声）**：在片元着色器里用两层 fbm 噪声互相扭曲 UV，混合青/蓝/紫/品红/琥珀五色，叠细噪点去色带。→ 登录页全屏；后台 hero 用 CSS 近似版。参考 [Stripe Sessions](https://stripe.com/sessions) 与 [Igloo Inc](https://www.igloo.inc/) 的材质叙事。
2. **流体丝带**：一条随时间与滚动弯曲的高光带，配大量留白（Stripe Sessions，二手观察）。
3. **粒子簇思考态**：200–600 个粒子按噪声场流动，周期性聚拢成“核”，中心密度高、边缘拖尾；配文字状态。→ AI 平台运行中，Canvas 2D 即可（[Google Design](https://design.google/library/the-next-interface-gemini)）。
4. **冰晶/体积折射**：程序化生长 + 半透明材质（[Igloo Inc 拆解](https://webgpu.com/showcase/igloo-inc-procedural-crystals)）。→ 只作登录页低配母题（CSS/SVG 折射 + 玻璃），不实作体积渲染。
5. **庆祝粒子**：confetti/光爆，单次 ≤1.2s，颜色取当前场景光谱。→ 游戏后台发布成功/达成，AI 平台可选。
6. **组件库灵感**：React Bits（React，copy-in 源码，2026-12 约 215–237 个组件，Glass Surface 于 2026-12-25 更新，更接近 iOS 观感、移动中保持清晰、各浏览器更快；[官网](https://reactbits.dev/)、[changelog](https://reactbits.dev/get-started/changelog)）；Vue Bits（Vue 3 单文件组件，[介绍](https://hysenlabs.com/projects/davidhdev-vue-bits)）；Inspira UI（Vue/Nuxt + Tailwind + motion-v，[介绍](https://reftrove.com/resources/inspira-ui)）。→ 取其“源码进项目、可审计、可降级”，不要整包依赖。

**Canvas/WebGL 落地守则【建议】**

- 每页最多 **1 个持续动画 canvas**；只放在 hero/登录/运行态局部，尺寸受容器约束。
- `devicePixelRatio` 上限 2（低端机 1.5）；`ResizeObserver` 防抖重建。
- `IntersectionObserver` 离屏暂停；`document.visibilitychange` 隐藏暂停；`prefers-reduced-motion` 或 L0 时直接不启动，渲染静态首帧（渐变/海报）。
- 监听 `webglcontextlost`，阻止默认并回退到 CSS 渐变；不把任何关键信息只放在 canvas 里。
- 动态 `import()` 特效模块；首屏不加载 three.js/GSAP。
- 动效组件 API 暴露 `paused`、`intensity`、`onReady`；首帧未就绪时显示静态占位，避免布局跳动。

### 5.4 玻璃拟态与液态渐变（CSS 实作）

#### 5.4.1 磨砂玻璃（全浏览器可用的基线）

```css
.glass {
  position: relative;
  background:
    linear-gradient(180deg, rgba(255, 255, 255, 0.08), rgba(255, 255, 255, 0.02)),
    var(--surface-glass);
  -webkit-backdrop-filter: blur(18px) saturate(160%);
  backdrop-filter: blur(18px) saturate(160%);
  border: 1px solid var(--border-hairline);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.14), var(--shadow-2);
}
/* 不支持 backdrop-filter：实色回退 */
@supports not ((backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px))) {
  .glass { background: var(--surface-solid); }
}
/* 系统减少透明：实色（支持有限，应用内还要有独立开关） */
@media (prefers-reduced-transparency: reduce) {
  .glass { background: var(--surface-solid); -webkit-backdrop-filter: none; backdrop-filter: none; }
}
```

- 暗色底上可用细白内高光；亮色底上改为 1px 深色描边 + 白色 70–86% 底，避免“脏灰”。
- **不要动画 `backdrop-filter` 的 blur 半径**（每帧重新模糊，代价高）；进出场只动 opacity/transform，玻璃静态存在。
- 玻璃文字对比度必须按**最坏背景**（背后是亮图/白底）验证：必要时在玻璃内加一层 `--scrim` 暗化（Apple 建议约 35% 暗化）。

#### 5.4.2 液态折射（Chromium 渐进增强）

原理：SVG 滤镜用 `feTurbulence` 生成噪声，再用 `feDisplacementMap` 位移 `backdrop-filter` 捕获的背景，使玻璃边缘产生弯折。**只有 Chromium 支持把 SVG 滤镜用于 `backdrop-filter`；Safari/WebKit 会丢弃整条声明（连同 blur），Firefox 不支持**。来源：[Vantezzen](https://vantezzen.io/blog/liquid-glass)、[PureCSS Liquid Glass](https://purecss.com/liquid-glass/)、[JohnTD：feDisplacementMap 折射](https://johntd.com/blog/refraction-with-feDisplacementMap)、[Lookbk 效果拆解](https://lookbk.dev/effects/liquid-glass-css)、[liquidglassdesign：Web 支持与回退](https://liquidglassdesign.com/blog/liquid-glass-web-performance-fallbacks)。

```html
<svg width="0" height="0" aria-hidden="true" style="position:absolute">
  <filter id="lg-refract" x="-20%" y="-20%" width="140%" height="140%" color-interpolation-filters="sRGB">
    <feTurbulence type="fractalNoise" baseFrequency="0.008 0.012" numOctaves="2" seed="7" result="noise"/>
    <feGaussianBlur in="noise" stdDeviation="2" result="softNoise"/>
    <feDisplacementMap in="SourceGraphic" in2="softNoise" scale="18" xChannelSelector="R" yChannelSelector="G"/>
  </filter>
</svg>
```

```css
/* 基础 .glass 已生效；这里只叠加增强。即使增强声明被 Safari 丢弃，也不影响基础磨砂或实色回退 */
@supports (backdrop-filter: url(#lg-refract)) {
  @media (prefers-reduced-transparency: no-preference) {
    .glass--liquid {
      backdrop-filter: url(#lg-refract) blur(3px) saturate(160%);
    }
  }
}
```

- 参数（`baseFrequency`、`scale`）需在 Chromium 实测调参；仅用于小面积浮层（命令面板边缘、AI 助手胶囊、登录徽标），不做整屏。
- 仍然保留 `.glass` 的磨砂或实色回退；提供应用内“材质强度：通透/均衡/不透明”。

#### 5.4.3 液态/极光渐变（CSS 近似，后台首选）

```css
.aurora {
  position: absolute; inset: 0; overflow: hidden; pointer-events: none;
  background: var(--bg-base);
  isolation: isolate;
}
.aurora::before {
  content: ""; position: absolute; inset: -30%;
  background:
    radial-gradient(38% 42% at 22% 28%, rgba(79, 124, 255, 0.55), transparent 62%),
    radial-gradient(34% 38% at 78% 22%, rgba(139, 92, 246, 0.45), transparent 65%),
    radial-gradient(40% 44% at 62% 78%, rgba(34, 211, 238, 0.35), transparent 66%),
    radial-gradient(30% 32% at 18% 82%, rgba(244, 114, 182, 0.26), transparent 68%);
  filter: blur(44px) saturate(135%);
  transform: translate3d(0, 0, 0) scale(1.06);
  animation: aurora-drift 24s ease-in-out infinite alternate;
}
/* 细噪点去色带：2–4% 透明度的内联 SVG feTurbulence 或重复噪声图 */
.aurora::after {
  content: ""; position: absolute; inset: 0; opacity: 0.05; mix-blend-mode: overlay;
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='160' height='160'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='2'/%3E%3C/filter%3E%3Crect width='160' height='160' filter='url(%23n)'/%3E%3C/svg%3E");
}
@keyframes aurora-drift {
  from { transform: translate3d(-3%, -2%, 0) scale(1.06) rotate(0deg); }
  to   { transform: translate3d(3%, 2%, 0) scale(1.12) rotate(6deg); }
}
/* 减少动态、L0、或用户点击“暂停动效”时：静止但保留色彩 */
@media (prefers-reduced-motion: reduce) {
  .aurora::before { animation: none; }
}
[data-motion="0"] .aurora::before,
.aurora[data-paused="true"]::before { animation-play-state: paused; }
```

- 大范围 `filter: blur()` 是静态光栅化成本，**动画只动 transform**；`will-change: transform` 只在动画期间保留。
- 该动画自动开始、持续 >5 秒 → L2/L3 场景必须提供可见的“暂停动效/播放动效”控制（WCAG 2.2.2）。

### 5.5 微交互与状态动效【建议】

| 类别 | 效果 | 时长/曲线建议 | 用途 | 约束 |
|---|---|---|---|---|
| 反馈 | 按钮按压 scale(.98)、hover 亮度/描边变化、焦点环 | 80–120ms，ease-out | 全场景 | 不改布局尺寸；`:active` 可被键盘触发 |
| 进出场 | 浮层 opacity 0→1 + translateY(4–8px)；命令面板 scale(.98→1) | 160–240ms，`cubic-bezier(.22,1,.36,1)` | 下拉、Popover、模态、命令面板 | 退场更快（≈70% 时长）；`prefers-reduced-motion` 只淡入不位移 |
| 页面/路由 | 内容淡入 + 4px 上移；View Transition 共享元素 | 200–280ms | 路由切换、列表→详情 | 不做全屏旋转/缩放转场 |
| 错峰 | 卡片/列表进入 stagger 30–50ms，总时长 ≤600ms | 每项 240–360ms | 工作台首屏、报告 | 仅首次进入；刷新/轮询不重播 |
| 数字 | count-up 600–900ms，tabular-nums | ease-out | 仪表盘、AI 指标 | 实时值直接更新；不遮住最终值 |
| 进度 | 进度条平滑插值；不确定进度用流光/脉冲 | 线性/缓动 | 导出、训练、发布 | 必须有文字百分比/阶段；不伪造进度 |
| 状态 | 运行中脉冲点、完成勾描边、错误轻抖（≤2 次，幅度 ≤2px） | 200–400ms | 任务、表单校验 | 不依赖颜色；错误抖动可被 reduced-motion 关闭 |
| 庆祝 | confetti/光爆/徽章弹入 | 600–1200ms 单次 | 游戏发布/达成、AI 可选 | 仅 L2+/L3；可关；不频闪；不遮挡操作 |

> 上表数值为本文建议基准，不是任何厂商的官方规格。实现时统一走 Token：`--dur-1 … --dur-5`、`--ease-out / --ease-in-out / --ease-spring`。

**只动合成层属性**：优先 `transform`、`opacity`；`filter`、`backdrop-filter`、`box-shadow`、`clip-path` 会触发重绘或重栅格化，只用于小面积、低频元素；**不要动画 `width/height/top/left`**。

### 5.6 滚动叙事（Scroll Storytelling）

| 层级 | 做法 | 场景 |
|---|---|---|
| 后台工作区 | **不做**滚动叙事；只做进入视口渐显（IntersectionObserver 一次）、阅读进度条（CSS scroll-driven） | OA 文档长页、发布说明 |
| 活动页/发布页 | 分节渐显 + 数字滚动 + 局部 sticky 标题 + 一个持续视觉主角（极光/丝带）；用 GSAP ScrollTrigger 或 CSS scroll-driven | 游戏后台活动专题、AI 平台版本发布页 |
| 品牌/登录页 | 可做完整滚动叙事（3D 漫画式分镜、材质演化），但首屏必须秒开、可跳过、不劫持滚动 | 登录/官网，一次性 |

- 参考：[Santioni Spirits](https://santionispirits.com/)（滚动 3D 漫画，[拆解](https://rickcreates.com/r/2026-10-05-santioni-spirits)）、[Lando Norris](https://landonorris.com/)（流体 + 滚动节奏，[案例](https://itsoffbrand.com/our-work/lando-norris)）、[ERA Residence](https://www.era-residence.com/)（昼夜切换，[说明](https://dokle.design/awards/era-residence-day-night-toggle-wordmark)）。
- **原则**：不劫持滚动、不锁滚动位置、不强制看完；任何叙事 3 秒内可理解核心信息；`prefers-reduced-motion` 时全部退化为静态分节。

### 5.7 命令面板（⌘K）：2026 后台的通用交互母题

Raycast 把启动器做成品类核心；命令面板则是它在 Web 后台最可落地的形态，也是 Figma“实验性导航”趋势在生产力工具里的安全答案。

**设计规范【建议，综合公开实践文】**

| 维度 | 规范 |
|---|---|
| 唤起 | 全局 `Ctrl+K` / `⌘K`，输入框内也生效；顶栏放一个“搜索框样式”的可见触发按钮并标注快捷键；移动端/窄屏用图标按钮 |
| 打开体验 | 打开即聚焦输入框；<100ms 出现（轻量挂载 + 虚拟列表）；带 scale(.98→1)+opacity 入场 180ms |
| 信息架构 | **按意图分组**（跳转 / 动作 / 最近 / 内容），不按字母；显示“最近使用”与“常用动作”；空输入时展示最近项 + 建议 |
| 可执行 | 不只是搜索：跳转页面、执行动作（新建审批、切换主题、触发导出、重跑任务、发布活动）、打开 AI 助手 |
| 检索 | 模糊匹配 + 关键词高亮 + 中文拼音/首字母可选；`>` 命令模式、`@` 实体过滤等前缀可选；结果上限 + “查看更多” |
| 键盘 | ↑↓ 移动、Enter 执行、Esc 关闭、Tab 在输入与结果间切换；每项右侧展示快捷键；底部有快捷键提示条 |
| 无障碍 | 触发按钮 `aria-haspopup="dialog"` / `aria-expanded`；面板 `role="dialog" aria-modal="true"` + 焦点陷阱；输入 `role="combobox" aria-expanded aria-controls aria-activedescendant`；结果 `role="listbox"` / `role="option"`；关闭后焦点归还触发元素；状态变化用 `aria-live="polite"` 播报结果数量（不逐字播报） |
| 视觉 | 玻璃面板（宽 640–720px，圆角 20px，居中偏上 15vh），分组小标题 12px、选中项用强调色 12% 底 + 内描边；图标 16px 单色；高亮用强调色不加粗 |
| 性能 | 超过 50 项虚拟滚动；搜索防抖 60–80ms；数据源按需加载（页面清单静态，业务对象走搜索接口） |
| 触屏/窄屏 | 全屏 sheet 模式；底部固定“取消” |

来源：[Setproduct 指南](https://setproduct.com/blog/command-palette-ui-design-guide)、[Joinery UI 模式](https://joineryui.com/patterns/command-palette)、[SaaSFrame 趋势](https://saasframe.io/blog/the-rise-of-cmd-k-why-every-saas-needs-a-search-modal-in-2026)、[OneDB 命令菜单基础](https://onedb.net/blog/command-menus-101)（均为 2026 年公开实践文，非标准）。

**三场景内容示例**

- **OA**：跳转（审批中心/通讯录/文档/日程）、动作（发起请假/新建文档/切换主题/暂停动效）、最近访问、联系人。
- **游戏后台**：跳转（活动配置/英雄/掉落/公告）、动作（发布活动/热更新/开新服/导出报表）、最近操作、按 ID 搜索玩家/订单。
- **AI 平台**：跳转（数据集/版本/增强任务/质量报告/导出）、动作（新建增强/重跑质量检查/导出数据集/打开 AI 助手）、最近任务、模型与数据集实体。

### 5.8 数据可视化：ECharts 6 的 2026 能力【一手】

来源：[ECharts 6 官方发布说明](https://echarts.apache.org/handbook/en/basics/release-note/v6-feature)

**已核验事实**

- **全新默认主题**（颜色与组件默认位置变化，如 legend 默认移到底部）；**动态主题切换**（运行时 `setTheme`）；**深色模式**（监听 `prefers-color-scheme` 自动切换）。
- 新图表：**弦图 Chord**、**蜂群图 Beeswarm**、**散点抖动 Scatter Jittering**、**断轴 Broken Axis**、增强的 K 线；**新矩阵坐标系 Matrix** 可把多个系列/组件声明式排进矩阵布局，也能组合不同图表类型做复杂可视化；可复用 custom series；笛卡尔 grid 新布局避免轴标签重叠。
- 版本兼容：`import "echarts/theme/v5"; echarts.init(el, "v5")` 可恢复 v5 观感。6.1（2026-10 前后）包含矩阵增强与安全修复（[Juas 综述](https://juas.dev/blog/browser-charts-dec-2026-recharts-3-11-echarts-6-1-observable-plot)、[版本对比](https://whatsnew.fyi/product/echarts/compare/5...6)）。

**可借鉴点（尤其 augmentor 已用 ECharts 6）**

1. **主题同源**：把全局 Token 映射成 `aurora-dark` / `aurora-light` 两套 ECharts 主题（背景透明、文字/轴线用 `--text-*`/`--border-*`、色板用 `--chart-1…6`），随应用主题 `chart.setTheme()` 切换；不要用 ECharts 自带默认色盘与页面打架。
2. **矩阵坐标系**做“训练流水线阶段 × 指标”或“数据质量维度总览”，一屏矩阵代替多张零散小图；**弦图**表达数据集/版本/来源之间的流转与构成；**蜂群图 + 抖动散点**表达大量样本分布（质量评分、增强前后对比）；**断轴**处理量级差异。
3. **数据动效克制**：首次入场 600–800ms 即可；实时轮询只做数据过渡（`setOption` 平滑更新），不重播入场动画；`prefers-reduced-motion` 时 `animation: false`。
4. 大屏/看板卡片的发光、渐变只作用于图表容器边缘与强调系列，坐标轴与网格保持低对比发丝线。
5. 游戏后台看板可直接复用同一主题 JSON；OA 只在报表页使用。

### 5.9 AI 原生界面动效（主要服务 augmentor）

来源：[Google Design：The Next Interface](https://design.google/library/the-next-interface-gemini)、[Movin：Motion for AI interfaces](https://movin.design/blog/motion-for-ai-interfaces/)、[Mantlr：Generative UI patterns 2026](https://mantlr.com/blog/generative-ui-patterns-2026)、[Builder.io：Designing generative UI](https://www.builder.io/blog/designing-generative-ui-in-an-agent-native-world)、[Adam Kinney：Eight dimensions of AI-native design](https://adamkinney.com/writing/eight-dimensions-of-ai-native-design/)（后四篇为二手实践观察）

| 模式 | 描述 | 落地建议 |
|---|---|---|
| 思考态（Thinking） | 粒子簇/呼吸光球替代 spinner；从“乱”到“聚拢成核”再到“输出”的三段式 | Canvas 2D，直径 96–160px；下方文字“正在分析数据质量… 2/5”；提供“停止” |
| 流式输出 | 文本逐字/逐块出现 + 光标微光；结构化结果用渐进骨架块 | 流式期间不做布局重排；光标闪烁频率 ≤1Hz 或改为呼吸；`aria-live` 只播报阶段完成而非逐字 |
| 生成占位 | 未知长度结果的骨架用 shimmer + 光谱扫光 | 低对比；reduced-motion 静态 |
| 进度可观测 | 阶段步骤条（解析 → 清洗 → 增强 → 评估 → 导出）配流光 | 进度基于真实事件；不确定时用脉冲不伪造百分比 |
| 可中断/可重试 | 停止、重试、回滚按钮始终可见 | 停止后保留已生成内容并标注“已停止” |
| 完成反馈 | 轻量 glow + 勾号描边；默认不做全屏 confetti | 若做庆祝，提供开关 |
| 对话入口 | 与 Raycast 一致：一个 composer 承载 Quick AI 与完整对话 | 玻璃抽屉/浮窗；输入框聚焦态用旋转渐变描边（L3 局部） |

**边界**：生成式 UI 的“布局自动重排”尚属前沿探索；企业场景优先稳定、可预期、可审计。所有 AI 动效都要有“静态可读的最终态”。

### 5.10 字体与排版

| 用途 | 建议字体栈 | 说明 |
|---|---|---|
| UI 正文/标题 | `"Geist", "Inter", system-ui, -apple-system, "Segoe UI", "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", "Noto Sans SC", sans-serif` | 拉丁与数字用 Geist，中文回退系统黑体（[Geist 官方](https://vercel.com/font) / npm `geist`） |
| 品牌大标题（可选） | `"Geist Serif", "Noto Serif SC", "Songti SC", Georgia, serif` | 仅登录/报告/活动页；中文衬线字体文件大，按需子集化或仅用于拉丁标题 |
| 数字/代码/版本号 | `"Geist Mono", ui-monospace, SFMono-Regular, Menlo, Consolas, monospace` | 指标与表格开启 `font-variant-numeric: tabular-nums` |
| 像素微标签 | `"Geist Pixel", "Geist Mono", monospace` | 仅 ≤14px 的拉丁大写标签/版本号/计数；中文不适用 |

- Geist Pixel 与 Geist Serif 是 Vercel 2026 年的两次字体发布（[Pixel](https://vercel.com/blog/introducing-geist-pixel)、[Serif](https://vercel.com/blog/introducing-geist-serif)），用法上“Serif 给标题第二声音、Pixel 给数字精密感”是其官方叙事。
- **中文 Webfont 体积大**：正文一律系统字体栈；品牌页如必须用中文衬线/特殊字重，只子集化用到的字并 `font-display: swap`，同时用 `size-adjust`/`ascent-override` 或占位降低 FOUT 引起的 CLS。
- 字号阶梯（建议）：12 / 13 / 14（UI 基准）/ 16 / 20 / 24 / 32 / 40 / 56；正文行高 1.5–1.6，标题 1.2–1.3；中文标题字距 0，拉丁大标题可 -0.01em～-0.02em（不要照搬 Vercel 的紧字距到中文）。
- 数字变化不引起宽度跳动：表格/指标统一 `tabular-nums`；标题可用 `text-wrap: balance`，正文 `text-wrap: pretty`（现代浏览器渐进增强）。

---

## 6. 性能与无障碍边界

### 6.1 性能预算（标准阈值 + 团队建议）

| 指标 | 外部标准 | 我们的目标【建议】 | 说明 |
|---|---|---|---|
| **INP**（Interaction to Next Paint） | 良好 **≤200ms**；需改进 200–500ms；差 >500ms（75 分位，分移动/桌面）【一手 [web.dev/inp](https://web.dev/articles/inp)】 | 桌面后台 **≤150ms**（p75） | 动效不能延迟输入反馈：先反馈（按下态/乐观更新），再计算 |
| LCP | 良好 ≤2.5s（Core Web Vitals） | 登录/首屏 ≤2.0s；后台工作区 ≤2.5s | 重特效一律懒加载 |
| CLS | 良好 ≤0.1 | ≤0.05 | 字体占位、图表容器定高、骨架尺寸与真实一致 |
| 长任务 | — | 单任务 ≤50ms；动画期间主线程任务 ≤16ms 级 | 大列表/解析/导出走 Worker 或分片 |
| 首屏 JS（gzip） | — | ≤180KB（不含按需路由与特效模块） | Motion 按需、GSAP/three.js 仅品牌页动态加载 |
| 首屏 CSS | — | ≤60KB（gzip） | 设计 Token 与基础组件内联关键样式 |
| 动画帧率 | — | 目标 60fps；低端机允许降级到静态 | 低端机判定用实测 + 应用内“降低动效”设置，不单靠硬件启发式 |
| 持续动画 canvas 数 | — | 每页 ≤1 个，且仅限 hero/运行态区域 | 离屏/隐藏/减动效即暂停 |

INP 拆分：Input Delay / Processing Duration / Presentation Delay；长任务阻塞交互会造成点击无反馈、队列堆积（[Chrome 指南](https://developer.chrome.com/docs/modern-web-guidance/guides/performance/identify-inp-causes)、[web.dev optimize INP](https://web.dev/articles/optimize-inp)、[Shopify 说明](https://shopify.dev/docs/storefronts/themes/best-practices/performance/understanding-inp)）。

### 6.2 性能守则

1. **只动合成层**：`transform`、`opacity` 优先；`filter`/`backdrop-filter`/大范围 `blur` 不做逐帧动画；不动画布局属性。
2. **玻璃与模糊的面积受控**：`backdrop-filter` 每个玻璃层都是独立合成/模糊成本；顶栏一条、弹窗一层即可；远程桌面、虚拟机、低端核显上可能明显掉帧 → 应用内“不透明模式”与 `prefers-reduced-transparency` 双保险。
3. **`will-change` 节制**：仅在动画前加、结束后移除；常驻 `will-change` 会吃显存。
4. **离屏即停**：`IntersectionObserver` + `visibilitychange` + 页面路由离开时销毁 rAF/定时器/WebGL 上下文。
5. **按需加载**：`import('gsap')`、`import('three')`、粒子模块只在实际渲染高光场景时加载；首屏不引入动画重库。
6. **长列表**：虚拟滚动（命令面板 >50 项、任务列表、日志）；必要时 `content-visibility: auto`（注意与查找/无障碍的兼容）。
7. **GPU 上下文**：同时存活的 WebGL 上下文数量有限，离开页面释放；监听 `webglcontextlost` 回退静态图。
8. **测量**：用 `web-vitals` 采集 INP；用 Performance 面板/Chrome Tracing 看掉帧；Lighthouse 仅作参考，后台长会话的真实交互数据更重要。

### 6.3 无障碍清单（WCAG 2.2 + 平台指南）

| 条款/指南 | 要求 | 对我们的具体动作 |
|---|---|---|
| **WCAG 2.2.2 Pause, Stop, Hide（A）** | 自动开始、持续 >5 秒、与其他内容并行的移动/闪烁/滚动内容，必须提供暂停/停止/隐藏机制 | L2/L3 的极光、粒子、流光、自动轮播一律配可见的“暂停动效/播放动效”按钮；按钮标签切换，不再设 `aria-pressed`（Chrome 指南）；**`prefers-reduced-motion` 不能替代暂停按钮** |
| **WCAG 2.3.1 三次闪烁（A）** | 任何内容每秒闪烁不超过 3 次 | 禁止全屏频闪；庆祝粒子不做高对比爆闪；错误抖动 ≤2 次 |
| **WCAG 2.3.3 Animation from Interactions（AAA）** | 交互触发的非必要动效应可禁用 | 视差、缩放、旋转、抖动、磁吸、3D tilt 全部在 `reduce` 下关闭；提供应用内强度开关 |
| **WCAG 1.4.3 对比度（AA）** | 正文 ≥4.5:1；大号文字 ≥3:1 | 玻璃上文字按最坏背景测；弱化文字（tertiary）仅用于非关键信息 |
| **WCAG 1.4.11 非文本对比（AA）** | 控件边界、图标、焦点指示 ≥3:1 | 输入框边界、图标按钮、焦点环在实色与玻璃底上都要达标 |
| **WCAG 2.4.7 / 2.4.11 焦点可见且不被遮挡（AA）** | 键盘焦点可见；不被作者创建的浮层/粘性栏完全遮挡 | 粘性顶栏自动隐藏时焦点进入即显现；Toast/底部提示不得盖住聚焦控件；命令面板焦点陷阱 |
| **WCAG 2.5.8 目标尺寸（AA，2.2 新增）** | 指针目标至少 24×24 CSS px | 表格行内操作按钮、图标按钮、关闭按钮不小于 24px（建议 32px 命中区） |
| **WCAG 2.5.7 拖拽动作（AA，2.2 新增）** | 拖拽操作要有单点/键盘替代 | 看板拖拽排序提供“上移/下移”菜单；滑块提供输入框 |
| **颜色不是唯一信号** | — | 稀有度、任务状态、审批结果、告警同时用图标/文字/形状冗余 |
| **深色模式可读性** | — | 避免纯黑底 + 纯白字（halation）；正文用 `--text-primary` 而非 #FFF；暗色下大标题字重略降 |
| **动态偏好写法** | — | 默认静态，`@media (prefers-reduced-motion: no-preference)` 内开启“减少动效时完全不做”的动画；`reduce` 分支只调参数（如放慢/缩短），不要依赖它去关全部（Chrome 指南） |
| **键盘与读屏** | — | 命令面板完整 combobox/listbox 语义；canvas 全部 `aria-hidden` 并提供文字等价；流式 AI 输出只播报阶段状态 |

参考：[WCAG 2.2](https://www.w3.org/TR/WCAG22/) · [Understanding 2.3.3](https://www.w3.org/WAI/WCAG22/Understanding/animation-from-interactions.html) · [Chrome Modern Web Guidance：Motion](https://developer.chrome.com/docs/modern-web-guidance/guides/ui-behaviors/motion) · [MDN prefers-reduced-motion](https://developer.mozilla.org/en-US/docs/Web/CSS/@media/prefers-reduced-motion)

### 6.4 降级矩阵

| 触发条件 | 玻璃 | 极光/流光 | 粒子/Canvas/WebGL | 位移/缩放类动效 | 数据动效 |
|---|---|---|---|---|---|
| 正常 L1–L3 | 全效果（按档） | 按档运行 | 按档运行 | 按档运行 | 正常 |
| `prefers-reduced-motion: reduce` 或应用内 L0 | 保留（玻璃不是运动） | 静止渐变，不漂移 | 不启动，显示静态首帧/文字状态 | 全部取消，仅保留 ≤100ms 颜色/透明度切换 | `animation: false`，直接跳新值 |
| `prefers-reduced-transparency: reduce` 或“不透明模式” | 实色 `--surface-solid`，去掉 backdrop-filter | 不变 | 不变 | 不变 | 不变 |
| 不支持 `backdrop-filter` | 实色回退 | 不变 | 不变 | 不变 | 不变 |
| 无 WebGL / 上下文丢失 | 不变 | CSS 渐变替代 | 静态渐变海报 | 不变 | 不变 |
| 不支持 scroll-driven / view transitions | 不变 | 不变 | 不变 | 退化为普通滚动/瞬时切换 | 不变 |
| 低端设备/远程桌面/省电 | 默认不透明 | 关闭漂移，仅静态 | 不启动 | 仅保留颜色变化 | 关闭入场动画 |
| 用户点击“暂停动效” | 不变 | 全部环境动画暂停 | 全部暂停并保持当前帧/静态 | 保留必要的功能反馈，取消装饰性运动 | 保留数值更新 |

### 6.5 禁止清单（红线）

- ✕ 把玻璃用在大段文字、表格、表单等内容容器上。
- ✕ 滚动劫持、锁滚动、强制横向滚动才能看到关键信息。
- ✕ 自动播放、无限循环且没有暂停按钮的背景动画/轮播。
- ✕ 全屏高对比频闪、超过每秒 3 次的闪烁。
- ✕ 关键信息只存在于 canvas/WebGL/动效中（无文字与 DOM 等价）。
- ✕ 为了动效延迟输入反馈；用假进度条冒充真实进度。
- ✕ 在后台工作区常驻 three.js/GSAP 全量包或大型视频背景。
- ✕ 每次轮询/刷新都重播数字滚动、入场 stagger、图表入场动画。
- ✕ 仅靠颜色区分状态、稀有度、告警。
- ✕ 自定义光标、磁吸按钮进入生产力工作区。

---

## 7. 三场景共用策略

### 7.1 场景画像

| 维度 | oa4rust（企业 OA） | laiyipao 运营后台（游戏） | augmentor（AI 训练数据平台） |
|---|---|---|---|
| 技术栈 | Vue 3 桌面 Web（Rust axum 后端），无存量包袱 | Vue 3 + 运营后台现有代码 | React 19 + Ant Design 6 + ECharts 6 + React Router 7 + Vite 8 + TS 5.9 |
| 用户与时长 | 全员、每天数小时 | 运营/策划、活动期高频 | 数据工程师/标注管理员、长会话 |
| 信息密度 | 高（审批、IM、文档） | 高（配置、看板、活动） | 高（数据集、任务、质量、版本） |
| 情绪诉求 | 可信、安静、耐看、不疲劳 | 有游戏调性、有节奏与成就感 | 专业、可观测、有“智能感” |
| 主要风险 | 花哨损害信任与效率 | 动效干扰配置准确性与数据判读 | 生成态动效干扰阅读、长时间视觉疲劳 |
| 默认强度 | **L1 静谧** | **L2 律动**（发布/达成时刻局部 L3） | **L2 律动**（运行态局部 L3 生成） |
| 默认主题 | 跟随系统（亮/暗同等） | 暗色优先 | 暗色优先 |

### 7.2 主题概念与六条原则

**「极光流体 × 静谧玻璃」**：深空石墨/雾白纸感的中性底上，内容以实色卡片 + 发丝线安静排列；极光光谱只作为“活的东西”的光；玻璃只作为浮在内容之上的功能层。

1. **内容实、浮层透**：内容层永远实色、高对比；玻璃只给 topbar、命令面板、弹窗/抽屉、Toast、Popover、AI 助手浮窗。
2. **光为状态服务**：极光/发光/流光只出现在主操作、选中、运行中、生成中、达成、在线——不做纯装饰的常驻光。
3. **一屏一主角**：每个页面最多一个持续动效（hero 极光、思考粒子、活动丝带三选一）；其余动效都是短时反馈。
4. **有因、有果、有时**：动效必须由交互或状态变化触发；时长 ≤240ms 为主；仅环境动画可长循环且必须可暂停。
5. **可关、可停、可降级**：`prefers-reduced-motion`、`prefers-reduced-transparency`、`prefers-contrast` + 应用内“动效强度 L0–L3 / 材质强度 / 暂停环境动效”三重控制。
6. **明暗同源、三场景同骨**：同一套 Token 名称、组件结构与动效语法；场景只改强调色、极光强度、默认档位与少数专属组件。

### 7.3 Design Token 草案【建议，待 Demo 实测对比度】

#### 7.3.1 色彩

| Token | 暗色 · 深空石墨 | 亮色 · 雾白纸感 | 用途 |
|---|---|---|---|
| `--bg-base` | `#0A0D14` | `#F5F4F1` | 应用底色（非纯黑/非冷蓝灰） |
| `--bg-subtle` | `#0F131C` | `#EEECE7` | 侧栏、次级区域 |
| `--bg-elevated` | `#151A25` | `#FFFFFF` | 弹层底、抬升区 |
| `--surface-solid` | `#161B27` | `#FFFFFF` | 内容卡片（实色） |
| `--surface-hover` | `#1C2333` | `#F7F6F3` | 行/项 hover |
| `--surface-glass` | `rgba(18, 24, 36, 0.62)` | `rgba(255, 255, 255, 0.68)` | 玻璃浮层（均衡） |
| `--surface-glass-strong` | `rgba(14, 19, 30, 0.82)` | `rgba(255, 255, 255, 0.86)` | 命令面板、含正文的玻璃 |
| `--border-hairline` | `rgba(255,255,255,0.08)` | `rgba(22,24,29,0.08)` | 发丝线、卡片边界 |
| `--border-strong` | `rgba(255,255,255,0.14)` | `rgba(22,24,29,0.16)` | 输入框、分段控件 |
| `--border-highlight` | `rgba(255,255,255,0.18)` | `rgba(255,255,255,0.90)` | 顶部内高光 |
| `--text-primary` | `#F3F6FB` | `#16181D` | 正文、标题 |
| `--text-secondary` | `#B6C1D4` | `#4B5160` | 次要文字 |
| `--text-tertiary` | `#8A97AD` | `#636A78` | 辅助/占位（非关键） |
| `--text-disabled` | `#5B6679` | `#A3A9B5` | 禁用 |
| `--accent` | `#5B8CFF` | `#2F5FE8` | 主操作、选中、链接、焦点 |
| `--accent-hover` | `#7AA2FF` | `#244FD0` | 强调 hover |
| `--accent-2` | `#8B5CF6` | `#6D3FE0` | 光谱紫（AI/生成） |
| `--accent-3` | `#22D3EE` | `#0A768C` | 光谱青（数据/辅助） |
| `--accent-4` | `#F472B6` | `#DB2777` | 光谱品红（游戏/庆祝） |
| `--success` | `#34D399` | `#15803D` | 成功 |
| `--warning` | `#FBBF24` | `#B45309` | 警告 |
| `--danger` | `#F87171` | `#DC2626` | 错误/危险 |
| `--info` | `#60A5FA` | `#1D4ED8` | 信息 |
| `--focus-ring` | `#8AB4FF` | `#2F5FE8` | 焦点环（≥3:1） |
| `--glow-accent` | `rgba(91,140,255,0.35)` | `rgba(47,95,232,0.20)` | 强调光晕 |
| `--scrim` | `rgba(4,6,10,0.72)` | `rgba(22,24,29,0.42)` | 模态遮罩、玻璃后暗化 |
| `--chart-1…6` | `#5B8CFF` `#22D3EE` `#8B5CF6` `#F472B6` `#FBBF24` `#34D399` | `#2F5FE8` `#0A768C` `#6D3FE0` `#DB2777` `#B45309` `#15803D` | ECharts/数据色板 |
| 极光光谱（装饰） | `#22D3EE → #4F7CFF → #8B5CF6 → #F472B6 → #FBBF24` | `#0891B2 → #2F5FE8 → #6D3FE0 → #DB2777 → #D97706`（透明度降低） | hero 渐变、光带、描边 |

> 对比度说明：上表为设计草案，已对**实色底**的静态配对做 WCAG 相对亮度计算（2026-12-29）：暗色主/次/三级文字对 `--bg-base` 分别约 17.9 / 10.7 / 6.6:1；亮色主/次/三级文字对 `--bg-base` 分别约 16.2 / 7.2 / 4.9:1；暗色 `--accent` 对 `--surface-solid` 约 5.4:1，亮色 `--accent` 对 `--bg-base` 约 4.9:1、对白底约 5.4:1；亮色 `--accent-3` 对白底约 5.3:1。**这些只是静态计算**：玻璃/半透明叠层上的文字必须按最坏合成背景（纯白/亮图）用工具实测，正文 ≥4.5:1、大字/控件/焦点 ≥3:1；`--text-disabled` 不参与对比度要求。

#### 7.3.2 圆角、阴影、间距、字体

| 类别 | Token 草案 |
|---|---|
| 圆角 | `--radius-xs 6px` · `--radius-sm 8px` · `--radius-md 12px`（按钮/输入/标签）· `--radius-lg 16px`（卡片）· `--radius-xl 20px`（面板/弹窗）· `--radius-2xl 28px`（hero 容器）· `--radius-full 999px` |
| 阴影（暗） | 主要靠边界与内高光：`--shadow-1: inset 0 1px 0 rgba(255,255,255,.04), 0 1px 2px rgba(0,0,0,.4)`；`--shadow-2: 0 12px 32px -12px rgba(0,0,0,.6)`；`--shadow-3: 0 24px 64px -16px rgba(0,0,0,.7)` |
| 阴影（亮） | `--shadow-1: 0 1px 2px rgba(22,24,29,.06)`；`--shadow-2: 0 8px 24px -8px rgba(22,24,29,.12)`；`--shadow-3: 0 24px 64px -16px rgba(22,24,29,.18)` |
| 间距 | 4 基数：2 / 4 / 6 / 8 / 12 / 16 / 20 / 24 / 32 / 40 / 48 / 64 |
| 控件高度 | sm 28px · md 32px（默认，高密度）· lg 40px（登录/营销） |
| 表格行高 | 紧凑 36px · 默认 40px · 宽松 48px（不随 hover 变化） |
| 字体 | `--font-sans` / `--font-display` / `--font-mono` / `--font-pixel` 见 5.10 |
| 字号 | `--text-xs 12/16` · `--text-sm 13/18` · `--text-base 14/22` · `--text-md 16/24` · `--text-lg 20/28` · `--text-xl 24/32` · `--text-2xl 32/40` · `--text-3xl 40/48` · `--text-display 56/60` |

#### 7.3.3 动效 Token

| Token | 值 | 用途 |
|---|---|---|
| `--dur-1` | `100ms` | 按压、hover 颜色/亮度 |
| `--dur-2` | `160ms` | 小元素进入、Tooltip、Toast |
| `--dur-3` | `240ms` | 下拉、Popover、命令面板、页面内容淡入 |
| `--dur-4` | `360ms` | 模态/抽屉、视图过渡 |
| `--dur-5` | `600ms` | hero 渐显单项、数字滚动上限 |
| `--dur-celebrate` | `900ms` | 庆祝动效总时长（≤1.2s 含收尾） |
| `--dur-ambient` | `24s` | 极光漂移循环（alternate） |
| `--ease-out` | `cubic-bezier(0.22, 1, 0.36, 1)` | 进入、展开、反馈 |
| `--ease-in-out` | `cubic-bezier(0.65, 0, 0.35, 1)` | 位移往返、环境漂移 |
| `--ease-in` | `cubic-bezier(0.4, 0, 1, 1)` | 退场 |
| `--ease-spring` | `cubic-bezier(0.34, 1.56, 0.64, 1)` | 仅游戏后台/AI 可选的小弹性（徽章、勾号） |
| `--stagger` | `40ms` | 列表错峰，上限 8 项 |
| 强度参数 | `--aurora-opacity` · `--glow-strength` · `--motion-scale` | 由 `data-motion` / `data-scene` 覆盖，见 7.4 |

**状态属性约定【建议】**

```html
<html data-theme="dark|light" data-scene="oa|game|ai" data-motion="0|1|2|3" data-material="glass|solid">
```

- `data-theme`：用户选择或跟随系统解析后的结果；`data-scene` 由各项目构建/配置注入；`data-motion` 默认取场景档位，可由用户覆盖或 `prefers-reduced-motion` 强制为 0；`data-material="solid"` 对应不透明/降级。

### 7.4 动效强度分级 L0–L3

| 级别 | 名称 | 包含效果 | 不包含 | 默认用于 |
|---|---|---|---|---|
| **L0** | 静止 | 仅 ≤100ms 的颜色/透明度状态切换；静态渐变；静态骨架占位；数值直接更新 | 一切位移、缩放、漂移、粒子、流光、shimmer | `prefers-reduced-motion: reduce`、应用内“关闭动效”、低端/远程桌面降级 |
| **L1** | 静谧 Quiet | L0 + 100–240ms hover/press/focus/浮层淡入（位移 ≤8px）+ Toast + 低对比骨架 shimmer + 首次进入的数字滚动/错峰淡入（一次性）+ 轻量 spotlight（可选） | 任何持续背景动画；3D tilt；庆祝粒子；粒子思考态；液态折射 | **OA 全站默认**；AI 平台表单/表格密集区（可作为降档选项） |
| **L2** | 律动 Rhythmic | L1 + 登录/工作台 hero 极光漂移（可暂停）+ 状态脉冲 + 进度流光 + 卡片 3D tilt（≤4°）+ 稀有度/强调光晕 + 低频庆祝（单次 ≤1.2s，可关）+ 克制的视图过渡 | 常驻粒子、整屏 WebGL、滚动劫持 | **游戏后台默认**；**AI 平台默认**（工作区）；OA 登录/空态一次性 |
| **L3** | 生成 / 展演 Generative | L2 + 粒子簇思考态 + 流式 shimmer/光标 + 液态玻璃折射（仅 Chromium 增强）+ 旋转渐变描边 + 小面积 WebGL 流体/丝带（登录/活动）+ confetti/光爆 + 滚动叙事（仅品牌页） | 进入表格/配置区；常驻不降级；无暂停控制 | **AI 运行中局部**、游戏活动发布/达成时刻、登录页高光、活动专题 |

**升档/降档规则**

- 只允许“局部升档”：页面默认档位由场景决定；某个组件可在特定状态短暂升到 L3（如任务运行时），状态结束自动回落。
- 降档立即生效：`prefers-reduced-motion: reduce` → 强制 L0；用户选择 → 覆盖场景默认；`data-material="solid"` 独立于动效档位。
- 任何 L2/L3 的自动持续动画都显示“暂停动效”按钮；暂停只影响环境动画，不影响必要的状态反馈。

### 7.5 特效 × 场景适配矩阵（共用策略核心）

图例：● 推荐/默认　◐ 限定场景或低强度使用　○ 不推荐

| # | 特效 / 元素 | 主要技术 | OA | 游戏后台 | AI 平台 | 共用方式与备注 |
|---|---|---|---|---|---|---|
| 1 | 实色卡片 + 发丝线 + 暖中性底 | CSS Token | ● | ● | ● | **三场景共用基础**；场景只改强调色与光晕强度 |
| 2 | 磨砂玻璃浮层（顶栏/面板/弹窗/Toast） | `backdrop-filter` | ● | ● | ● | **共用组件**；实色回退 + 不透明模式 |
| 3 | 液态折射玻璃（feDisplacementMap） | SVG filter + backdrop | ○ | ◐ | ◐ | 仅 Chromium 增强；小面积（胶囊、徽标、命令面板边缘），默认关闭或仅 L3 |
| 4 | 极光流体 hero 背景 | CSS 渐变+blur / Canvas | ◐ | ● | ● | **共用组件**，强度参数不同：OA 仅登录/空态，游戏/AI 工作台 hero |
| 5 | WebGL 丝带 / 流体首屏 | OGL / three.js | ○ | ◐ | ◐ | 仅登录页/活动专题；动态加载 + 静态海报回退 |
| 6 | 程序化冰晶/体积材质 | three.js/WebGPU | ○ | ◐ | ○ | 仅品牌时刻；不实作体积渲染，可用 SVG/CSS 折射近似 |
| 7 | 命令面板 ⌘K | 自研 headless + ARIA | ● | ● | ● | **三场景共用核心组件**；各项目注入自己的动作与数据源 |
| 8 | 发丝线表格 + 固定行高 + 行 hover | CSS | ● | ● | ● | 共用；不做 hover 行高变化 |
| 9 | Spotlight hover 跟随光斑 | CSS 变量 + radial-gradient | ◐ | ● | ● | 共用；仅统计卡/快捷入口/活动卡；触屏与 L0 关闭 |
| 10 | 卡片 3D tilt | CSS perspective / Motion | ○ | ◐ | ◐ | 仅 L2+；幅度 ≤4°，reduced-motion 关闭；不进表格/表单 |
| 11 | 按钮/控件微交互（spring、按压） | CSS / Motion | ● | ● | ● | 共用；OA 仅颜色/轻位移，游戏/AI 可用轻微弹性 |
| 12 | 数字滚动 count-up | JS / CSS @property | ◐ | ● | ● | 共用；仅首次进入或单次结果，不随轮询重播 |
| 13 | 骨架 shimmer | CSS 渐变位移动画 | ● | ● | ● | 共用；低对比，reduced-motion 静态 |
| 14 | 状态脉冲点（运行中/在线） | CSS box-shadow/scale | ◐ | ● | ● | 共用；必须配文字状态；可暂停 |
| 15 | 进度流光条 / 旋转渐变描边 | CSS @property / conic-gradient | ◐ | ● | ● | 共用；OA 仅导入导出/长任务；AI 运行态主力 |
| 16 | 流式 shimmer / 逐字光标 | CSS / JS 流式 | ○ | ○ | ● | AI 专属；不逐字播报，布局稳定 |
| 17 | 粒子簇“思考态” | Canvas 2D | ○ | ◐ | ● | AI 运行态主角；游戏仅匹配/生成中可借；共用同一 Canvas 模块 |
| 18 | Confetti / 光爆庆祝 | Canvas 2D | ○ | ● | ◐ | 仅 L2+/L3、单次 ≤1.2s、可关；AI 默认关；禁止全屏频闪 |
| 19 | 稀有度光晕 / 强调色语义 | CSS shadow/gradient | ○ | ● | ○ | 游戏后台专属；色 + 图标 + 文字冗余 |
| 20 | 视图过渡（主题切换/列表→详情） | View Transitions API | ● | ● | ● | 共用；渐进增强；主题切换用圆形扩散 260ms |
| 21 | 滚动驱动渐显 / 阅读进度 | CSS scroll-driven | ◐ | ● | ◐ | 仅登录、长文档、活动/发布页；工作区表格不用 |
| 22 | 滚动叙事 / 横向滚动分镜 | GSAP ScrollTrigger | ○ | ◐ | ○ | 仅营销专题/登录；不劫持滚动；可跳过 |
| 23 | 视差背景 | JS/CSS | ○ | ◐ | ○ | 仅 hero、低幅、可关；前庭风险 |
| 24 | 粘性顶栏滚动隐藏 | `scroll-state(scrolled)` | ◐ | ◐ | ◐ | 仅长内容页；键盘焦点进入即显现；默认常驻 |
| 25 | ECharts 6 主题（矩阵/弦图/蜂群） | ECharts 6 | ◐ | ● | ● | 共用主题 JSON；OA 仅报表；图表动效克制 |
| 26 | Geist Serif 大标题 | 字体 | ◐ | ● | ● | 登录/报告/活动页/发布说明；不进密集界面 |
| 27 | Geist Pixel 微标签 | 字体 | ◐ | ● | ● | 版本号、模型指标、战绩、Token 计数等小面积 |
| 28 | 磁吸按钮 / 自定义光标 / 背景视频 | — | ○ | ○ | ○ | 易误触、性能差或资源重；三场景均不推荐 |

### 7.6 三种场景的“皮肤”设定（同一骨架，不同表情）

| 维度 | OA · 静谧版 Quiet | 游戏后台 · 律动版 Rhythmic | AI 平台 · 生成版 Generative |
|---|---|---|---|
| 默认动效档 | L1（登录/空态可一次性 L2） | L2（发布/达成时刻局部 L3） | L2（任务运行态局部 L3） |
| 主强调 | 蓝 `--accent #5B8CFF` + 青 `--accent-3` 点缀 | 紫 `--accent-2 #8B5CF6` + 品红 `--accent-4` + 琥珀 `#FBBF24` 做稀有度 | 紫 `#8B5CF6` → 青 `#22D3EE` 渐变作为生成色；交互仍用蓝 `--accent` |
| 极光强度 `--aurora-opacity` | 0.20–0.28（仅登录/空态） | 0.50–0.60（工作台 hero、活动页） | 0.40–0.55（登录、运行中 hero） |
| 玻璃使用位置 | 顶栏、命令面板、弹窗/抽屉、Toast | 顶栏、命令面板、弹窗、活动 hero 浮层 | 顶栏、命令面板、AI 助手抽屉、运行监控浮层 |
| 持续动画 | 无（登录页极光除外，且可暂停） | hero 极光 + 运行状态脉冲 | 思考粒子 + 流式 shimmer + 进度流光（仅运行中） |
| 庆祝 | 无 | confetti/光爆/徽章弹入，≤1.2s，单次 | 默认仅轻量 glow + 勾号；可选开启庆祝 |
| 标题/标签字体 | 系统黑体；数字 Geist Mono | 活动页可用 Geist Serif 大标题；版本/战绩用 Geist Pixel | 登录/报告用 Geist Serif；模型指标/Token 用 Geist Mono/Pixel |
| 默认主题 | 跟随系统 | 暗色优先 | 暗色优先 |
| 信息密度 | 最高（13px 基准、36–40px 行高） | 高（13–14px、40px 行高） | 中高（14px、40–44px 行高） |
| 代表画面 | 安静的审批工作台 + 一条极光只出现在登录页 | 带流体光带的运营工作台 + 稀有度卡 + 发布成功光爆 | 运行中的训练任务卡：粒子思考态 + 流式日志 + 光谱进度条 |

### 7.7 可交互本地示例建议包含的组件（供下游设计/实现）

1. **全局控制条**：场景皮肤（OA / 游戏 / AI）× 主题（暗 / 亮 / 跟随系统）× 动效强度（L0–L3）× 材质（通透 / 均衡 / 不透明）× “暂停环境动效”按钮（标签在 暂停动效/播放动效 间切换）。
2. **玻璃顶栏**：发丝线、搜索框样式命令入口、快捷键提示、主题切换（圆形扩散 View Transition）。
3. **命令面板**：分组（跳转/动作/最近）、键盘全流程、ARIA、毛玻璃 + 可选液态折射增强。
4. **极光 Hero**：CSS 近似版（默认）+ 可切换 Canvas/WebGL 版；离屏暂停、静态回退、暂停按钮。
5. **统计卡**：数字滚动、spotlight hover、趋势迷你图。
6. **任务/运行卡**：进度流光、状态脉冲、粒子思考态（L3）、流式 shimmer、停止/重试。
7. **反馈组件**：玻璃模态/抽屉、Toast 堆叠、成功勾号、错误轻抖、confetti（仅游戏皮肤且可关）。
8. **数据表格**：发丝线、固定行高、状态色 + 图标 + 文字冗余、密度切换。
9. **ECharts 6 主题联动**：矩阵/弦图/蜂群/折线，随主题 `setTheme` 切换，reduced-motion 关闭动画。
10. **降级对照面板**：一键模拟 `prefers-reduced-motion`、`prefers-reduced-transparency`、无 `backdrop-filter`、无 WebGL。

---

## 8. 技术选型建议

### 8.1 分层架构（框架无关）

```text
┌─────────────────────────────────────────────────────────────┐
│ 场景层  data-scene = oa | game | ai   （只覆盖少量语义 Token） │
├─────────────────────────────────────────────────────────────┤
│ 组件层  GlassPanel / CommandPalette / AuroraHero / StatCard  │
│         ThinkingOrb / ProgressGlow / SpotlightCard …         │
│         （行为与 ARIA 一致；React/Vue 各自薄封装或 Web Component）│
├─────────────────────────────────────────────────────────────┤
│ 动效层  CSS transitions/keyframes + WAAPI（80%）             │
│         Motion / motion-v（presence、layout、spring，可选）   │
│         Canvas 2D 粒子模块 / 动态 import 的 GSAP·WebGL（高光） │
├─────────────────────────────────────────────────────────────┤
│ Token 层 tokens.css（--bg/--text/--accent/--dur/--ease/…）   │
│         + data-theme / data-motion / data-material 属性      │
│         + 导出 JSON 给 ECharts 主题与 AntD ConfigProvider     │
└─────────────────────────────────────────────────────────────┘
```

- **Token 单一来源**：`tokens.css` 用 CSS 自定义属性；同一份 JSON/TS 常量导出给 ECharts 主题与 AntD token，避免三处手抄。
- **80/15/5 原则**：80% 微交互动效纯 CSS；15% 复杂进出场/重排用 Motion 家族；5% 品牌高光才用 GSAP/Canvas/WebGL，且全部动态加载。

### 8.2 选型对比

| 需求 | 首选 | 备选 | 不建议 | 理由 |
|---|---|---|---|---|
| 微交互/浮层进出场 | 纯 CSS transition/keyframes | WAAPI | JS 动画库做 hover | 零依赖、可被 reduced-motion 直接覆盖 |
| 列表重排/退场/spring | Motion（React）/ motion-v（Vue） | WAAPI | 手写 rAF 补间 | 官方维护、layout/presence 成熟、支持 reduced motion |
| 品牌页滚动叙事 | GSAP 3.13+（ScrollTrigger）动态 import | CSS scroll-driven + IntersectionObserver | 全站 ScrollSmoother | 免费商用、时间线强；仅品牌时刻加载 |
| 极光背景 | CSS 径向渐变 + blur + 噪点 | Canvas 2D / OGL shader | 全屏 WebGL 常驻 | 80% 观感、成本极低、易降级 |
| 粒子思考态/庆祝 | Canvas 2D 自研小模块 | React Bits/Vue Bits 源码改造 | three.js 粒子 | 体积小、可控、易暂停 |
| 玻璃浮层 | CSS backdrop-filter + 实色回退 | 液态折射增强（Chromium） | 依赖 SVG filter 做基线 | 兼容性与可读性 |
| 路由/主题过渡 | View Transitions API 渐进增强 | CSS 淡入 | 全屏旋转转场 | Baseline 2026-12（跨文档） |
| 图表 | ECharts 6 原生主题注册 + `setTheme` | 自定义 SVG 轻图表 | 另引第二套图表库 | augmentor 已用 ECharts 6；矩阵/弦图/蜂群直接受益 |
| 字体 | Geist 家族（拉丁/数字）+ 系统中文字体栈 | 仅系统字体 | 全量中文 Webfont | 体积与 CLS |
| 命令面板 | 自研 headless 核心 + 完整 ARIA | 成熟无样式库二次封装 | 纯搜索弹窗 | 需执行动作、键盘优先、三端复用 |

### 8.3 三个项目的接入映射【建议】

| 项目 | 接入方式 | 专属重点 | 注意 |
|---|---|---|---|
| **oa4rust**（Vue 3 桌面 Web） | `tokens.css` + 场景 `data-scene="oa"`；全局控制条（主题/强度/材质）；顶栏与命令面板玻璃；登录页一次性 L2 极光 | 侧栏调暗一档、图标精简、审批状态色 + 图标冗余、长文档阅读进度 | 无存量包袱，最适合作为 Token 基线验证场；IM 列表避免持续动画 |
| **laiyipao 运营后台**（Vue 3） | 复用同一 Token 与组件；`data-scene="game"`；按需 `motion-v`；庆祝与稀有度组件独立成包 | 稀有度光谱/光晕、发布成功 confetti、活动 hero 极光、版本 Pixel 标签、ECharts 看板主题 | 配置表单区强制 L1；庆祝可关；不要把游戏 HUD 风格带入数据配置表 |
| **augmentor**（React 19 + AntD 6 + ECharts 6） | `tokens.css` 基础上用 AntD `ConfigProvider` 将主色/圆角/字体/表面色映射到同一 Token（优先改 token 而非覆盖选择器；可开启 CSS 变量输出/zeroRuntime，具体以所装版本为准）；ECharts 注册 `aurora-dark/light` 主题并 `setTheme`；`data-scene="ai"` | 思考粒子、流式 shimmer、光谱进度、矩阵/弦图/蜂群、AI 助手玻璃抽屉、Geist Serif 报告标题 | AntD 默认样式与自定义 Token 双轨要统一到 seed/alias token；轮询更新不重播动画；流式输出保持布局稳定 |

AntD 6 主题说明参考（二手）：[Querystack：Ant Design 6 变化与迁移](https://querystack.tech/post/ant-design-6-what-changed-and-how-to-migrate-your-existing-codebase-9e0ecd)、[EZToolSet：zeroRuntime 与主题 Token](https://eztoolset.com/stop-overriding-ant-design-css-how-zeroruntime-works-with-theme-tokens-in-ant-design-6)。

### 8.4 风险与缓解

| 风险 | 影响 | 缓解 |
|---|---|---|
| 新 CSS 能力跨浏览器不一致 | 滚动动画/过渡/scroll-state 在部分浏览器失效或异常 | 全部 `@supports` 渐进增强 + 静态默认；上线前 Chromium/Firefox/Safari 实测 |
| 大面积 `backdrop-filter`/blur 掉帧 | 低端 Windows 核显、远程桌面、虚拟机 | 不透明模式、减少透明偏好、限制玻璃面积、不逐帧动画 blur |
| 液态折射仅 Chromium | Safari 用户完全无效果或整条声明失效 | 基础 `.glass` 独立声明；增强放在 `@supports (backdrop-filter: url(...))` 内 |
| AntD 6 与自定义 CSS 双轨 | 主题切换时组件颜色不同步 | 以 Token 为唯一来源映射 ConfigProvider；避免 `!important` 覆盖；视觉回归 |
| ECharts 主题切换与动画重播 | 主题切换闪烁、轮询卡顿 | 用 `setTheme` 官方路径；实时更新只做数据过渡；reduced-motion 关闭动画 |
| 中文字体体积/FOUT | 首屏慢、CLS | 正文系统字体栈；仅品牌页子集化中文标题字；字体度量覆盖 |
| 三项目框架不同导致动效行为漂移 | Token 统一但手感不一致 | 共用组件行为规范与同一组时长/缓动 Token；Motion 家族统一语义；Demo 作为验收基准 |
| 动效伤害 INP | 长会话后台变卡 | 只动合成层、重库懒加载、离屏暂停、INP 实测（p75 ≤150ms 目标） |
| 无障碍遗漏 | 合规与可用性风险 | 6.3 清单进验收；Demo 内置降级对照面板；自动化 axe + 手动键盘/读屏抽检 |

---

## 9. 参考清单（带可访问链接）

> 类型：**一手**＝官方/标准/原始页面；**二手**＝第三方拆解、测量、汇总。日期为发布或检索所见时间。

### 9.1 获奖站点与年度案例

| # | 参考 | 链接 | 类型 | 可借鉴点 |
|---|---|---|---|---|
| R01 | Awwwards Sites of the Year | [awwwards.com/websites/sites_of_the_year](https://www.awwwards.com/websites/sites_of_the_year/) | 一手 | 年度获奖全景；SOTY 2025 为 Lando Norris 官网（OFF+BRAND） |
| R02 | Lando Norris 官网 | [landonorris.com](https://landonorris.com/) · [OFF+BRAND 案例](https://itsoffbrand.com/our-work/lando-norris) · [技术描述](https://webgpu.com/showcase/mclaren-f1-driver-lando-norris-official-website) | 一手 + 二手 | 单一主角流体背景 + 滚动叙事节奏 |
| R03 | Igloo Inc | [igloo.inc](https://www.igloo.inc/) · [Webby 获奖页](https://winners.webbyawards.com/2026/websites-and-mobile-sites/features-design/best-visual-design-aesthetic/361001/igloo-inc) · [程序化冰晶拆解](https://webgpu.com/showcase/igloo-inc-procedural-crystals) · [UI Skills](https://uiskills.design/websites/igloo-inc) | 一手 + 二手 | 材质叙事统一性、shader-driven UI、体积数据 |
| R04 | The Renaissance Edition | [Webby 获奖页](https://winners.webbyawards.com/2026/websites-and-mobile-sites/features-design/best-visual-design-aesthetic/372642/the-renaissance-edition) | 一手 | Webby 2026 Best Home Page 参考入口 |
| R05 | Pentagram Archive | [Webby 汇总](https://sovtiva.com/journal/award-winning-websites-editorial-navigation-sovtiva-2026) | 二手 | Webby 2026 Best UX；档案/知识库检索体验参考 |
| R06 | Dropbox Brand | [CSSDA WOTY 汇总](https://techweeklys.com/websites-of-the-year) · [Awwwards](https://www.awwwards.com/sites/dropbox-brand) · [Webflow 案例](https://webflow.com/customers/dropbox) | 一手 + 二手 | CSSDA 年度站 9.03；品牌站富交互动效叙事 |
| R07 | Santioni Spirits | [santionispirits.com](https://santionispirits.com/) · [拆解](https://rickcreates.com/r/2026-10-05-santioni-spirits) · [制作解析](https://animorio.com/en/journal/santioni-how-its-made) | 一手 + 二手 | FWA of the Month 2026-08；滚动 3D 漫画、声音设计 |
| R08 | Why Zero | [拆解](https://rickcreates.com/r/2026-09-07-why-zero) · [奖项说明](https://bunqlabs.com/insights/web-design-awards-explained) | 二手 | FWA of the Month 2026-07；单概念 + 倒计时母题 |
| R09 | Resn Portfolio | [Foro3D 报道](https://foro3d.com/en/2026/octubre/resn-y-el-portfolio-que-convirtio-el-webgl-en-experiencia-tactil.html) | 二手 | 实时 WebGL + 自定义 shader + 空间音频；长按手势统一多模态 |
| R10 | Threejs-Punk | [作者博文](https://andersonmancini.dev/blog/threejs-punk-fwa-site-of-the-day) | 一手 | FWA Site of the Day 2026-10-03；WebGPU 渐进增强的游戏化视觉 |
| R11 | 197 Historias Ilustradas | [Codrops 拆解](https://tympanus.net/codrops/2026/12/21/197-historias-ilustradas) | 二手 | 绘本→WebGL 站点的完整工程拆解 |
| R12 | ERA Residence | [era-residence.com](https://www.era-residence.com/) · [昼夜切换说明](https://dokle.design/awards/era-residence-day-night-toggle-wordmark) | 一手 + 二手 | SOTD 2026-08-31；昼夜主题切换的叙事化表达 |
| R13 | FWA 官网 | [thefwa.com](https://thefwa.com/) | 一手 | FWA of the Day 每日评选；持续追踪入口 |
| R14 | 获奖站实测与趋势（二手） | [dappasol：Award-winning websites](https://dappasol.com/guides/award-winning-websites) · [Digital Strategy Force：沉浸式体验主导 2026 Awwwards](https://digitalstrategyforce.com/journal/why-are-immersive-experiences-dominating-the-2026-awwwards) | 二手 | 12 个获奖站 4 个不用 WebGL、首屏 1.4–20MB；重不是必要条件 |

### 9.2 头部产品设计系统

| # | 参考 | 链接 | 类型 | 可借鉴点 |
|---|---|---|---|---|
| R15 | Linear：A calmer interface for a product in motion | [linear.app/now/behind-the-latest-design-refresh](https://linear.app/now/behind-the-latest-design-refresh) · [Changelog](https://linear.app/changelog/2026-03-12-ui-refresh) | 一手 | 减图标、降结构对比、侧栏调暗、暖中性灰、保留自定义主题 |
| R16 | Raycast：The New Raycast | [raycast.com/blog/the-new-raycast](https://raycast.com/blog/the-new-raycast) · [技术深潜](https://raycast.com/blog/a-technical-deep-dive-into-the-new-raycast) | 一手 | 有品味的 Liquid Glass；命令面板；统一 AI composer；tags；不换心智 |
| R17 | Vercel Geist Pixel | [vercel.com/blog/introducing-geist-pixel](https://vercel.com/blog/introducing-geist-pixel) | 一手 | 像素字体仅用于小面积数字/标签/Logo |
| R18 | Vercel Geist Serif | [vercel.com/blog/introducing-geist-serif](https://vercel.com/blog/introducing-geist-serif) | 一手 | 标题的“第二声音”，与 Sans 同系统 |
| R19 | Stripe Sessions 2026 | [stripe.com/sessions](https://stripe.com/sessions) · [Newsroom](https://stripe.com/en-br/newsroom/news/sessions-2026) · [Fountn 观察](https://fountn.design/website/stripe-sessions) · [Refto 观察](https://refto.one/stripe-sessions-2026) | 一手 + 二手 | 一条 WebGL 丝带作为唯一主角；暖→冷渐变 + 留白 |
| R20 | Apple Liquid Glass | [Newsroom](https://www.apple.com/newsroom/2025/06/apple-introduces-a-delightful-and-elegant-new-software-design/) · [HIG Materials](https://developer.apple.com/design/human-interface-guidelines/materials) · [MacRumors iOS 27 改进](https://www.macrumors.com/2026/06/10/how-liquid-glass-is-changing-in-ios-27) | 一手 + 二手 | 玻璃只用于功能/导航层；Reduce Transparency / Increase Contrast；可读性优先 |
| R21 | Framer 3.0 | [framer.com/updates/framer-3](https://www.framer.com/updates/framer-3) · [3D Transforms](https://framer.com/updates/agent-3d-transforms) · [July Update](https://framer.com/updates/july-update-2026) | 一手 | Agents、Branching、3D Transforms、Page Effects、A11Y 属性 → 效果组件化 |
| R22 | Figma：Top Web Design Trends for 2026 | [figma.com/resource-library/web-design-trends](https://www.figma.com/resource-library/web-design-trends/) | 一手 | 3D/沉浸、实验性导航、深色模式、极繁主义、可持续设计 |
| R23 | Google Design：The Next Interface | [design.google/library/the-next-interface-gemini](https://design.google/library/the-next-interface-gemini) | 一手 | Living Layouts、粒子簇思考态、生成式界面 |
| R24 | 第三方 Token/界面测量（仅线索） | [pocketui：Linear](https://pocketui.app/design-md/linear) · [pocketui：Raycast](https://pocketui.app/design-md/raycast) · [memocore：Vercel](https://memocore.ai/memos/6ac38dcc8fa4c72b3756ae4c) · [memocore：Vercel dashboard](https://memocore.ai/memos/6ac38d5d8fa4c72b3756ae4a) · [memocore：Stripe](https://memocore.ai/memos/6ab62874af51aac421da88ac) | 二手 | 时长/缓动/配色观察，非官方规格，不可直接当规范 |
| R25 | 趋势综述（旁证） | [Rajesh R Nair：UI/UX trends 2026](https://rajeshrnair.com/blog/design/ui-ux/ui-design-trends-2026-bento-grids-glassmorphism.html) · [Boompow：Web design trends 2026](https://boompow.ninja/web-design-trends-2026) · [UIxDraft](https://uixdraft.com/blog/web-design-trends-2026) | 二手 | bento、精炼玻璃、可变字体、克制动效、无障碍默认；反 scroll-jacking |

### 9.3 技术规范、性能与无障碍

| # | 参考 | 链接 | 类型 | 可借鉴点 |
|---|---|---|---|---|
| R26 | MDN：`animation-timeline` | [developer.mozilla.org/…/animation-timeline](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/animation-timeline) | 一手 | Baseline 2026-10；滚动驱动动画 |
| R27 | MDN：`@view-transition` | [developer.mozilla.org/…/@view-transition](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/@view-transition) | 一手 | 跨文档视图过渡 Baseline 2026-12；渐进增强 |
| R28 | CSS Wrapped 2026 | [chrome.dev/css-wrapped-2026](https://chrome.dev/css-wrapped-2026/) | 一手 | scroll-state、元素级视图过渡、锚点+transform、border-shape、focusgroup、customizable select、OpaqueRange、AnimationEvent.animation |
| R29 | web.dev Baseline 2026 / Interop 2026 | [web.dev/baseline/2026](https://web.dev/baseline/2026) · [Interop 2026](https://web.dev/blog/interop-2026) | 一手 | 跨浏览器可用性总览 |
| R30 | Motion 官网与 changelog | [motion.dev](https://motion.dev/) · [changelog](https://motion.dev/changelog) · [Motion UI](https://motion.dev/magazine/introducing-motion-ui) · [motion-v（npm）](https://www.npmjs.com/package/motion-v) | 一手 | React/Vue 统一动效层；spring、layout、presence、LazyMotion、ScrollTimeline |
| R31 | GSAP | [gsap.com](https://gsap.com/) · [GSAP × Webflow](https://gsap.com/blog/webflow-GSAP/) · [3.15 综述（二手）](https://synqro.co/blog/gsap-webflow-animation) | 一手 + 二手 | 3.13+ 全插件免费商用；品牌页时间线/滚动叙事 |
| R32 | WebGPU 与 three.js 成本 | [WebGPU（Wiki）](https://en.wikipedia.org/wiki/WebGPU) · [three.js WebGPU 支持](https://threejsresources.com/webgpu/browser-support) · [WebGL vs WebGPU 成本](https://medium.com/@prismetic-group/three-js-webgl-or-webgpu-and-what-each-one-costs-c4368b6d1738) · [迁移指南](https://utsubo.com/blog/webgpu-threejs-migration-guide) | 一手 + 二手 | WebGPURenderer +93.9KB gzip、自动 WebGL2 回退；后台不建议全量 three.js |
| R33 | Liquid Glass on Web（实现与回退） | [Vantezzen](https://vantezzen.io/blog/liquid-glass) · [PureCSS](https://purecss.com/liquid-glass/) · [JohnTD](https://johntd.com/blog/refraction-with-feDisplacementMap) · [Lookbk](https://lookbk.dev/effects/liquid-glass-css) · [liquidglassdesign：Web 性能与回退](https://liquidglassdesign.com/blog/liquid-glass-web-performance-fallbacks) | 二手 | feTurbulence + feDisplacementMap；仅 Chromium 支持 backdrop SVG filter，Safari 丢整条声明 |
| R34 | 透明/对比偏好 | [css.dev：prefers-reduced-transparency](https://css.dev/at-rules/prefers-reduced-transparency) · [MDN](https://developer.mozilla.org/docs/Web/CSS/Reference/At-rules/@media/prefers-reduced-transparency) · [css.dev：prefers-contrast](https://css.dev/at-rules/prefers-contrast) | 一手 + 二手 | reduced-transparency 支持有限；prefers-contrast 广泛可用 |
| R35 | Chrome Modern Web Guidance：Motion | [developer.chrome.com/…/ui-behaviors/motion](https://developer.chrome.com/docs/modern-web-guidance/guides/ui-behaviors/motion) | 一手 | >5s 自动动画需暂停/停止/隐藏；暂停按钮标签切换不设 aria-pressed；no-preference 包裹 |
| R36 | WCAG 2.3.3 Animation from Interactions | [w3.org/WAI/WCAG22/Understanding/animation-from-interactions](https://www.w3.org/WAI/WCAG22/Understanding/animation-from-interactions.html) · [WCAG 2.2](https://www.w3.org/TR/WCAG22/) | 一手 | 前庭障碍风险；交互触发动画应可禁用；C39/SCR40 技术 |
| R37 | MDN：prefers-reduced-motion | [developer.mozilla.org/…/prefers-reduced-motion](https://developer.mozilla.org/en-US/docs/Web/CSS/@media/prefers-reduced-motion) | 一手 | 媒体查询用法 |
| R38 | INP 与响应性 | [web.dev/articles/inp](https://web.dev/articles/inp) · [optimize INP](https://web.dev/articles/optimize-inp) · [Chrome：识别 INP 原因](https://developer.chrome.com/docs/modern-web-guidance/guides/performance/identify-inp-causes) · [Shopify：理解 INP](https://shopify.dev/docs/storefronts/themes/best-practices/performance/understanding-inp) | 一手 + 二手 | ≤200ms 良好 / 200–500ms 需改进 / >500ms 差；输入延迟/处理/呈现延迟 |
| R39 | ECharts 6 发布说明 | [echarts.apache.org/…/v6-feature](https://echarts.apache.org/handbook/en/basics/release-note/v6-feature) · [Juas：ECharts 6.1 综述](https://juas.dev/blog/browser-charts-dec-2026-recharts-3-11-echarts-6-1-observable-plot) · [版本对比](https://whatsnew.fyi/product/echarts/compare/5...6) | 一手 + 二手 | 新默认主题、动态 setTheme、深色模式、弦图、蜂群、抖动、断轴、矩阵坐标系、v5 主题恢复 |
| R40 | Ant Design 6 主题（二手） | [Querystack](https://querystack.tech/post/ant-design-6-what-changed-and-how-to-migrate-your-existing-codebase-9e0ecd) · [EZToolSet：zeroRuntime 与 Token](https://eztoolset.com/stop-overriding-ant-design-css-how-zeroruntime-works-with-theme-tokens-in-ant-design-6) | 二手 | Seed→Map→Alias token、CSS 变量输出、zeroRuntime；改 token 而非覆盖选择器 |

### 9.4 交互模式、组件灵感与 AI 界面

| # | 参考 | 链接 | 类型 | 可借鉴点 |
|---|---|---|---|---|
| R41 | 命令面板设计指南 | [Setproduct](https://setproduct.com/blog/command-palette-ui-design-guide) · [Joinery UI](https://joineryui.com/patterns/command-palette) · [SaaSFrame](https://saasframe.io/blog/the-rise-of-cmd-k-why-every-saas-needs-a-search-modal-in-2026) · [OneDB](https://onedb.net/blog/command-menus-101) | 二手 | 全局快捷键、分组、最近项、可执行动作、键盘与 ARIA、空态 |
| R42 | React Bits | [reactbits.dev](https://reactbits.dev/) · [changelog](https://reactbits.dev/get-started/changelog) · [第三方介绍](https://everydev.ai/tools/react-bits) | 一手 + 二手 | copy-in 动画/背景/玻璃组件源码；Glass Surface 2026-12 更新 |
| R43 | Vue Bits / Inspira UI | [Vue Bits 介绍](https://hysenlabs.com/projects/davidhdev-vue-bits) · [Inspira UI 介绍](https://reftrove.com/resources/inspira-ui) | 二手 | Vue 3 对应动效组件与 Vue/Nuxt 着色器/背景组件灵感 |
| R44 | AI 界面动效与生成式 UI | [Movin：Motion for AI interfaces](https://movin.design/blog/motion-for-ai-interfaces/) · [Mantlr：Generative UI patterns 2026](https://mantlr.com/blog/generative-ui-patterns-2026) · [Builder.io](https://www.builder.io/blog/designing-generative-ui-in-an-agent-native-world) · [Adam Kinney](https://adamkinney.com/writing/eight-dimensions-of-ai-native-design/) | 二手 | 思考态、流式、渐进组件、可中断、稳定最终态 |

---

## 10. 局限、未核验项与后续计划

### 10.1 局限与未核验项（诚实声明）

- **设计 Token 测量**：Linear/Raycast/Vercel/Stripe 的时长、缓动、色值部分来自第三方拆解，不是官方设计规范；本文仅用于方向判断，落地数值以 7.3 的草案与 Demo 实测为准。
- **获奖页细节**：The Renaissance Edition、Pentagram Archive 等仅核验了奖项归属，未逐帧分析其动效；Igloo Inc、Lando Norris 的技术细节部分来自第三方拆解。
- **FWA 年度奖**：截至检索日未找到 2026 年度奖公布结果，采用月度/每日获奖为样本。
- **2026 新 CSS 能力**：CSS Wrapped 2026 所列多为 Chrome 先行能力，部分尚未跨浏览器 Baseline；`prefers-reduced-transparency` 支持仍有限。本文给出的版本号来自官方页面/第三方汇总，落地前须在目标浏览器矩阵复测。
- **ECharts 6.1 / three.js r188 / Motion 版本号**：来自二手综述或官方 changelog，接入时以项目实际锁定的版本为准。
- **对比度**：7.3 色板只对实色底上的文字/强调色静态配对做了相对亮度计算（见 7.3.1 下方说明）；半透明玻璃、渐变、hover 叠加态与图表色带的实际对比取决于背后内容，必须在 Demo 中按最坏背景用工具实测，本次未做浏览器内渲染测量。
- **Google Design《The Next Interface》**：属探索性概念，不代表已产品化的标准模式。

### 10.2 下一步（衔接后续任务）

1. **设计评审**：确认主题名「极光流体 × 静谧玻璃」、L0–L3 分级、三场景默认档位与 Token 草案。
2. **可交互本地示例**：按 7.7 组件清单实现单页 Demo（场景 × 主题 × 强度 × 材质可切换，含降级对照面板），优先验证：玻璃可读性、极光性能、命令面板可用性、粒子思考态观感、ECharts 主题联动。
3. **实测验收**：对比度工具（正文 ≥4.5:1、控件/焦点 ≥3:1）、Performance/INP（目标 p75 ≤150ms）、帧率（低端机降级路径）、键盘全流程、`prefers-reduced-motion` / 减少透明 / 无 WebGL 降级。
4. **用户确认后再推广**：先以 Token 层 + 基础组件接入 oa4rust（无存量包袱），再迁移 laiyipao 运营后台与 augmentor；三个项目共用同一份组件行为规范与验收清单。

---

*文档结束 · 调研截止 2026-12-29 · 外部链接与浏览器支持状态可能随时间变化，引用时请注明检索日期。*
