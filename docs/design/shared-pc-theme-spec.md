# 三项目共用 PC 主题规范 —— 「极光流体 × 静谧玻璃」

> 版本：v1.1（v4 纯 GLASS 满档示例已获用户验收；新增 §15 五端统一主壳补丁） · 日期：2026-12-29 · 作者：design-system-architect（AgentTeams / shared-pc-theme-2026 / t3），v5 补丁：shell-architect（AgentTeams / unified-pc-shell-2026 / t1）
> 上游依据：[2026 PC 前端潮流视觉与特效参考](./2026-pc-theme-references.md)（t1，下称「调研」）、[三项目 PC 前端现状盘点与共享主题接入契约](./shared-pc-theme-audit.md)（t2，下称「审计」）
> 下游消费者：t4 可交互本地示例（demo-builder）、t5 独立评审（visual-critic）、v5 统一主壳阶段（unified-pc-shell-2026 / t2–t8），以及后续经用户批准的三项目接入 PR
> **v5 权威契约**：用户已验收 v4 纯 GLASS 满档示例并选择「统一主壳 + 子应用挂载」；本规范中与 v4/v5 决策冲突的条款一律以 [五端统一 GLASS 主题与统一 PC 主壳架构契约](./unified-pc-shell-contract.md) 及本文件 §15 为准。
> 规范用语：**必须**（MUST，验收硬门槛）／**应当**（SHOULD，偏离需在 PR 说明理由）／**可以**（MAY，可选增强）

---

## 0. 摘要（先看这一页）

**一句话**：把调研提出的「极光流体 × 静谧玻璃（Aurora Fluidity × Quiet Glass）」落成一套**框架无关、只加层不改值、可降级、可暂停、可验收**的 PC 主题规范：暖蓝黑（暗）／雾白纸感（亮）的实色内容面是骨，磨砂玻璃只浮在顶栏与浮层，极光光谱只在品牌时刻、主操作与活状态上出现；三项目共用同一套结构、材质、动效令牌，只通过 `data-pct-scene` 切换表情。

**十条已定结论**

1. **令牌真源与命名**：唯一真源 `packages/shared-pc-theme/tokens/tokens.json` → 生成 `tokens.css`；公共层只用 `--pct-*` 命名、`.pct-*` 类名、`@keyframes pct-*`、`data-pct-*` 根属性（审计 §7 契约，t3 确认并细化为 §3、§11）。
2. **令牌分三层**：原语 → 语义 → 场景皮肤；公共层只定义 `--pct-*`，三项目适配器做 `--pct-*: var(现有变量)` 的反向别名，**绝不重定义** `--lyp-*`／`--el-*`／`--canvas`／`--brand`／`--color-*`／`--ai-*`，不改任何现有令牌值（§3.1、§3.5）。
3. **统一的是结构与材质，不是主色**：中性底、文字、边框、圆角、间距、字号、阴影、玻璃、动效全部统一；强调色按场景皮肤取值——OA 靛蓝 `#818CF8`（暗）／`#4F46E5`（亮）、游戏后台橙 `#FF6B35`、AI 平台蓝 `#1677FF`，均**沿用各项目既有语义主色**，既有组件继续消费原变量，公共 `.pct-*` 组件按 §3.3 分槽取色；既有基线中的两处对比度缺口（laiyipao 橙底白字、AntD 亮色蓝）与统一主色评审列 §13 Q4。
4. **强调色拆三槽**：`--pct-accent-fill`（实心底）／`--pct-on-accent`（其上文字）／`--pct-accent-ink`（作文字、链接、图标时的强调色）。原因：实测 AntD 默认蓝 `#1677FF` 作小号文字仅 4.19:1（暗面）／4.10:1（白底），白字压在其上仅 4.10:1，必须分槽才能既保留品牌色又满足 WCAG 1.4.3（§4.3、§4.4）。
5. **发丝线不是控件边界**：实测 `rgba(255,255,255,.08)` 类发丝线对比度仅 1.1–1.3:1，`rgba(255,255,255,.14)` 仅 1.66:1，不满足 WCAG 1.4.11 的 3:1。新增 `--pct-border-control`（暗 `#64748B`，3.30–4.08:1；亮 `#7C8491`，3.43–3.77:1）专用于输入框、复选框、分段控件等**需要边界来识别**的控件；发丝线只做分隔与装饰（§4.5）。
6. **玻璃可读性契约**：玻璃分两档——常规玻璃（暗 `.68`／亮 `.78`，只用于顶栏与轻浮层，只允许 primary／secondary 文字）与强玻璃（暗 `.86`／亮 `.92`，用于模态、抽屉、命令面板、Toast，必须叠在 `--pct-scrim` 之上，允许三级文字）。在最坏背板下实测：暗色强玻璃+遮罩 16.79／10.02／6.16，亮色 15.14／6.77／4.63，全部 ≥4.5:1（§4.6）。
7. **动效按三层治理**：常驻氛围层（A）／交互反馈层（B）／数据动效层（C），叠加 L0–L3 强度档位与场景默认（OA＝L1、游戏后台＝L2 且表单区强制 L1、AI 平台＝L1 且运行态局部升 L3）。**所有 >5s 的自动持续动效必须可暂停**：新增根属性 `data-pct-paused` 与可见的「暂停动效／播放动效」按钮（`aria-pressed`），暂停只冻结环境动画，不冻结必要的状态反馈与数值更新；`prefers-reduced-motion: reduce` 强制降到 L0 且不替代暂停按钮（§6）。
8. **运行流畅写进契约**（2026-12-29 用户决策 m00833：取消体积预算，只看运行流畅）：体积只记录实测、不设上限；零 webfont、零外链、零运行时依赖。运行期只动 `transform`／`opacity`，每页持续动画 canvas ≤1、DPR ≤2、离屏与隐藏即停；INP p75 ≤150ms、CLS ≤0.05、长任务 ≤50ms，主壳以 `IntersectionObserver` + `PerformanceObserver` 守卫并在超阈值时自动停帧（§9）。
9. **延续既有资产并明确升级点**：oa4rust 的深中性底+靛蓝/青渐变（`--ai-gradient-*`、`--ai-glass-*`）、命令面板（`AppShell.vue` `role="dialog"`）、骨架 shimmer、`focus-visible`、明暗切换全部保留；laiyipao 的橙色强调、五元素色、`--lyp-glass-*`、`skeleton-bar`、`lyp-page-in` 全部保留；augmentor 的 AntD `ConfigProvider` 与 ECharts 走主题映射。升级点是「加光谱、加玻璃分级、加动效分层与暂停、补 ARIA 与对比度、补契约测试」，不改既有值（§8）。
10. **先 Demo 后落地**：本规范不直接改三项目任何代码；先由 t4 按 §12 产出可交互本地示例，t5 按 §12.3 验收，用户满意后才按 §11 的分期路线逐项目接入，每项目独立 PR、独立开关、独立回滚（§11）。

**v4 用户验收与 v5 统一主壳修订（v1.1，详见 §15 与 [unified-pc-shell-contract.md](./unified-pc-shell-contract.md)）**

1. v4 示例（`docs/design/preview/`）已获用户验收：移除 L0–L3 档位、氛围/平面材质切换与降级模拟，固定极光玻璃满档氛围，Dock 仅保留 SCENE / MODE / 暂停；§6.2 的档位与 §12.1 的档位/材质/降级模拟控制**不再作为用户可见 UI 要求**。
2. 底层自动兜底（`prefers-reduced-motion: reduce`、`prefers-reduced-transparency: reduce`、`@supports not (backdrop-filter)`）与手动暂停是唯一的用户可见/系统级行为，**不对用户暴露降级选项**。
3. 范围由三 PC 项目扩展为五端：新增 `oa4rust/mobile`（uni-app，本次只覆盖 H5）与 `laiyipao/miniapp`（uni-app，本次只覆盖 H5）；品牌语义层只读、共享 `--pct-*` 层与 PC 专属玻璃层三层分离，两端 H5 不注入 PC 专属玻璃层。
4. 交付形态由「三项目独立接入」升级为「统一 PC 主壳 + 同源 iframe 挂载 + `pct-shell` v1 `postMessage` 主题同步」；契约测试保留 CSP/对比度/a11y/运行流畅/品牌语义守卫，放宽僵化文件数与类数断言，新增公共层白名单与令牌一致性守卫。

**关键数字速查**

| 维度 | 统一值 |
|---|---|
| 暗色底／面 | `#0A0D14` 底 · `#161B27` 内容面 · `#151A25` 抬升面 |
| 亮色底／面 | `#F5F4F1` 底 · `#FFFFFF` 内容面 · `#EEECE7` 次级底 |
| 三级文字（暗，对内容面） | `#F3F6FB` 15.89:1 · `#B6C1D4` 9.48:1 · `#8A97AD` 5.83:1 |
| 三级文字（亮，对白面） | `#16181D` 17.76:1 · `#4B5160` 7.94:1 · `#636A78` 5.44:1 |
| 圆角 | 6 / 8 / 12 / 16 / 20 / 28 / full |
| 间距栅格 | 8px 主栅格，4px 半格，2px 仅发丝级 |
| 控件高度 | 28 / 32 / 40px；表格行高 36 / 40 / 48px |
| 布局尺寸 | 顶栏 56 · 侧栏 240/64 · 底栏 56 · 内容最大宽 1600 · 命令面板 680px |
| 动效时长 | 100 / 160 / 240 / 360 / 600 / 900ms；极光循环 24s；错峰 40ms |
| 玻璃 | `blur(18px) saturate(160%)`；常规 `.68`/`.78`；强 `.86`/`.92` + scrim |
| 公共层 CSS 增量 | 仅记录实测 gzip／端（m00833 取消体积预算，不设上限） |
| 性能红线 | INP p75 ≤150ms 目标 · CLS ≤0.05 · 长任务 ≤50ms · 每页持续动画 canvas ≤1 |

---

## 1. 规范定位、范围与依据

### 1.1 目标

- 给 oa4rust（OA 工作台，Vue 3）、laiyipao admin（游戏管理后台，Vue 3 + Element Plus）、augmentor web（AI 数据增强工具台，React 19 + AntD 6）一套**同一语言、不同表情**的 2026 视觉与动效规范。
- 让 t4 的本地示例可以**照表实现**：令牌名、类名、根属性、动效分层、特效清单、对比度读数、验收项全部在本文可查。
- 让三项目后续接入**只加层不改值**：不触碰既有令牌真源、不触发既有契约测试变红、每端可单独回滚。

### 1.2 范围

| 在范围内 | 不在范围内 |
|---|---|
| 设计令牌：色彩（暗/亮）、渐变、玻璃、阴影、圆角、间距与 8px 栅格、字号与字体族、动效时长与缓动、层级 | 三项目代码改动、公共包实际创建、npm 发布（均为用户批准后的后续任务） |
| 组件视觉规范：按钮、表单、卡片/KPI、表格、标签/徽标、导航壳、浮层、命令面板、反馈与加载、图表、AI 专属、游戏后台专属、登录 Hero | 业务页面信息架构、路由、接口与数据模型 |
| 动效三层模型、L0–L3 档位、28 项特效清单、暂停与降级机制 | 具体动画库选型落地（Motion/GSAP 的引入时机由各项目按需决定，本规范只规定预算与降级） |
| 性能预算、WCAG 2.2 约束、对比度实测读数、验收门禁 | 后端、构建流水线改造、CI 配置改动（仅给出建议门禁） |
| 现有资产延续与升级点、三项目接入契约摘要与分期路线 | 品牌色对比度修复与统一主色评审（独立事项，见 §13 Q4） |

### 1.3 依据与证据口径

- **趋势与概念**：调研 §0、§4–§7（FWA 2026 样本、Linear/Raycast/Vercel/Stripe/Apple/Framer/Figma/Google 拆解、CSS 原生能力与基线、性能与无障碍边界、三场景策略）。本规范把调研的「建议」收敛为可执行的「必须／应当／可以」。
- **现状与契约**：审计 §2–§7（三项目技术栈、令牌、门禁、接入契约、风险 R1–R21、开放问题 Q1–Q8）。凡与既有契约冲突之处，本规范一律服从既有契约（只加层不改值）。
- **对比度读数**：本文 §4.4、§4.6 的所有比值由 WCAG 2.x 相对亮度公式计算（sRGB 通道线性化后 `0.2126R+0.7152G+0.0722B`，`(L1+0.05)/(L2+0.05)`），计算脚本放在 gitignored `tmp/`，不随文档入库。**口径限制**：只计算静态实色底与按 alpha 合成后的玻璃底；玻璃下方真实页面内容、抗锯齿、色彩管理、显示器差异均未实测，t4/t5 应在浏览器内用实际合成像素复核关键浮层。
- **未核验项**：WebGL 效果仅有二手拆解来源（调研 §10.1）；液态折射仅 Chromium 支持且需 `@supports` 探测；Geist 系列字体未随仓库分发，本规范只把它们放在字体栈首位，不产生网络请求。

### 1.4 不可协商的底线

1. **调研三红线**：玻璃不进内容层；自动持续 >5s 的动效必须可暂停/停止/隐藏，`prefers-reduced-motion` 不能替代暂停按钮，禁止全屏频闪；重特效不得伤 INP。
2. **审计三红线**：不改三项目既有令牌值与契约文件（oa4rust `o2-design.css` 与 `packages/ui/src/theme/*.css`、laiyipao `tokens.css`、augmentor `vite.config` 分包顺序）；公共层不引入框架依赖、不写全局 reset、不覆盖 `.el-*`／`.ant-*`；用户批准前对三项目零改动。
3. **本规范新增底线**：任何文字若在某种材质上达不到 4.5:1（大字 3:1），就必须换材质或换文字层级，而不是「看起来还行」；`hairline` 永不作为控件的唯一可见边界；禁用色、占位符、装饰图形不得承载唯一的关键信息。

---

## 2. 设计原则与主题概念

### 2.1 主题概念：「极光流体 × 静谧玻璃」

- **骨（静谧精密）**：暖蓝黑（暗 `#0A0D14`，不是纯黑）与雾白纸感（亮 `#F5F4F1`，不是纯白）的暖中性底；内容全部落在实色面 `--pct-surface` 上，1px 发丝线分隔，信息密度高但呼吸感稳定。
- **光（极光流体）**：青→蓝→紫→粉→琥珀的光谱只在「品牌时刻」（登录/空态/Hero）、「主操作与选中」、「活状态」（运行中、进度、思考态）出现；它是有意义的信号，不是墙纸。
- **皮（静谧玻璃）**：玻璃只浮在内容之上——顶栏、下拉/气泡、模态/抽屉、命令面板、Toast、AI 助手。玻璃是「层级提示」，不是内容容器。
- **动（有因有果）**：每个动效必须能回答「它帮用户理解了什么」；反馈 ≤240ms，一次性数据动效 ≤900ms，庆祝 ≤1.2s；没有输入就不该有持续运动，除非它是可暂停的氛围主角。

### 2.2 六条设计原则

| # | 原则 | 落地规则 |
|---|---|---|
| P1 | **实色为骨，玻璃为皮** | 卡片、表格、表单、正文一律 `--pct-surface` 实色；玻璃只用于浮层（§4.6 白名单） |
| P2 | **光谱是信号** | 极光渐变只用于品牌时刻、主操作、选中、活状态；一屏至多一个「主角」 |
| P3 | **一屏一主角** | 同一视口内持续动画的氛围主角 ≤1 个；装饰光斑不得与主内容抢注意力 |
| P4 | **动效有因有果有时** | 交互反馈 80–240ms；数据动效首次/单次 ≤900ms；庆祝 ≤1.2s；禁止无意义的常驻抖动 |
| P5 | **可暂停、可降级、可静态** | 每个特效都有静态最终态；reduce→L0；solid 材质；无 WebGL/无 backdrop-filter 都有回退 |
| P6 | **密度分场景，规范不分裂** | OA 最密（13px 基准、36–40px 行高），游戏/AI 13–14px；同一套令牌，只调场景槽位 |

### 2.3 三场景皮肤总览

| 维度 | OA 工作台（`data-pct-scene="oa"`） | 游戏后台（`data-pct-scene="game"`） | AI 平台（`data-pct-scene="ai"`） |
|---|---|---|---|
| 皮肤名 | 静谧 Quiet | 律动 Rhythmic | 生成 Generative |
| 主强调（沿用既有） | 靛蓝 `#818CF8` 暗／`#4F46E5` 亮 | 橙 `#FF6B35`（既有 `--lyp-accent`） | 蓝 `#1677FF`（AntD `colorPrimary`） |
| 光谱副色 | 青 `#22D3EE` 暗／`#0E7490` 亮 | 紫 `#C9A7FF`（既有 `--lyp-ai-accent`） | 紫 `#8B5CF6`／文字用 `#A78BFA` |
| 品牌渐变 | 靛蓝→青 | 橙→玫红（沿用既有 `--lyp-accent-grad` 方向） | 蓝→紫；生成态紫→青 |
| 默认动效档 | L1（登录/空态可一次性 L2） | L2（配置表单区强制 L1；发布/达成局部 L3） | L1 静止；运行态局部 L3，结束回落 L1 |
| 极光强度 `--pct-aurora-opacity` | 暗 `.22`／亮 `.16` | 暗 `.55`／亮 `.38` | 暗 `.45`／亮 `.32` |
| 光晕强度 `--pct-glow-strength` | `.35` | `.90` | `.80` |
| 持续动画 | 仅登录页极光（可暂停） | Hero 极光漂移、状态脉冲、进度流光 | 运行态思考粒子簇、流式 shimmer/光标、旋转渐变描边 |
| 庆祝 | 不启用 | 单次 confetti/光爆 ≤1.2s，可关 | 默认仅轻量 glow+勾号，庆祝可选 |
| 字体表情 | 系统黑体 + 等宽数字；登录/报告可用 Geist Serif | 活动页 Geist Serif；版本号/战绩/Token 用 Geist Pixel/Mono | 报告/登录 Geist Serif；指标与 Token 用 Geist Mono/Pixel |
| 密度 | 13px 基准；行高 36–40px；侧栏 240/64 | 13–14px；行高 40px | 14px 基准；行高 40–44px |
| 暗/亮现状 | 已有 `data-theme` 双主题与切换器 | 首期仅暗色（`html.dark`）；亮色为规划 | 首期默认亮色；暗色随主题开关逐步补齐 |

---

## 3. 令牌架构（Token Architecture）

### 3.1 三层令牌模型

```
┌──────────────────────────────────────────────────────────────────────┐
│ L0 原语（Primitives）  --pct-color-*、--pct-size-* 等                 │
│    仅 tokens.json 内部与文档使用；组件不得直接消费                      │
├──────────────────────────────────────────────────────────────────────┤
│ L1 语义（Semantic）    --pct-bg-base / --pct-surface / --pct-text-*   │
│    --pct-border-* / --pct-glass-* / --pct-accent-* / --pct-dur-* …    │
│    三项目共用；组件与 .pct-* 类只消费这一层                             │
├──────────────────────────────────────────────────────────────────────┤
│ L2 场景皮肤（Scene skin） :root[data-pct-theme][data-pct-scene="…"]   │
│    只覆写少量槽位：accent-fill/on-accent/accent-ink/accent-soft/glow、 │
│    accent-2、aurora-opacity、glow-strength、默认档位相关强度参数        │
└──────────────────────────────────────────────────────────────────────┘
```

**命名规则（必须）**

- CSS 自定义属性：`--pct-<类别>-<语义>[-<变体>]`，全小写连字符；类别用 `bg`、`surface`、`text`、`border`、`accent`、`spectrum`、`gradient`、`glass`、`shadow`、`glow`、`radius`、`space`、`font`、`dur`、`ease`、`z` 等。
- 类名：`.pct-<block>[-<element>][--<modifier>]`（BEM 风格），状态类 `.is-*` 仅限挂在 `.pct-*` 元素上；`@keyframes` 一律 `pct-*` 前缀；根属性与分区属性一律 `data-pct-*`。
- 公共层**不得**出现：裸元素选择器、`*`、`:root` 单独选择器（必须带 `[data-pct-theme]`）、`.el-*`／`.ant-*`／`.o2-*` 覆盖、未加前缀的 keyframes、`!important`（唯一例外：`data-pct-paused="true"` 下的 `animation-play-state: paused`，以及 `data-pct-motion="0"` 的降级阻断）。
- 特异性控制：组件规则用 `:where()` 包裹上下文；主题/皮肤覆写允许 `:root[data-pct-theme="dark"][data-pct-scene="game"]` 两级属性选择器。

### 3.2 根属性协议（DOM Protocol）

| 属性 | 取值 | 缺省（属性不存在） | 语义 |
|---|---|---|---|
| `data-pct-theme` | `dark` \| `light` | 未启用公共层 | 公共令牌生效开关 + 明暗选择 |
| `data-pct-scene` | `oa` \| `game` \| `ai` | 视为 `oa`（仅当 theme 已设） | 场景皮肤槽位 |
| `data-pct-motion` | `0` \| `1` \| `2` \| `3` | 按场景默认（oa=1、game=2、ai=1） | 动效强度档位 L0–L3 |
| `data-pct-material` | `glass` \| `solid` | `glass` | 材质：solid 时所有玻璃浮层退化为实色面并去 `backdrop-filter` |
| `data-pct-paused` | `true` \| `false` | `false` | 环境动画暂停开关（仅冻结常驻氛围层，不冻结必要反馈） |
| `data-pct-zone`（分区） | `calm` \| `expressive` \| `run` | 无 | 子树级档位约束：`calm` 上限 L1；`expressive` 允许单次庆祝到 L3；`run` 允许运行态 L3 氛围（AI 思考态/流式、游戏发布） |
| `data-pct-tier`（可选） | `lite` \| `full` | JS 探测或 `full` | 低端设备降级：`lite` 时等价 `material=solid`、档位上限 L1、DPR 上限 1.5、不启动 Canvas/WebGL |

> **v5 覆盖说明（§15）**：上述 `data-pct-motion`／`data-pct-material`／`data-pct-tier` 作为 CSS 内部实现与系统自动兜底保留，**不得**再作为用户可见的档位、材质或降级选项暴露；`data-pct-paused` 与暗/亮切换是仅有的用户可见控制。根属性同步集合收敛为 `data-pct-theme`、`data-pct-scene`、`data-pct-paused`。

**与三项目现有机制的共存**

| 项目 | 现有机制（保留不动） | 公共层新增 | 关系 |
|---|---|---|---|
| oa4rust | `<html data-theme="dark\|light">`，`createThemeProvider()`／`useTheme()` 维护，`localStorage` 持久化，跨标签同步 | `data-pct-theme` 与 `data-theme` 取同值；`data-pct-scene="oa"`；`data-pct-motion` 等 | 两属性并存；公共 CSS 不写 `[data-theme]` 规则，不覆盖 `o2-design.css` 的 `[data-theme="dark"]` 块 |
| laiyipao admin | `<html lang="zh-CN" class="dark">` 写死，Element Plus 暗色靠 `html.dark` | 首期默认 `data-pct-theme="dark"`、`data-pct-scene="game"`；亮色令牌已定义，用户可在主题切换中启用（见 §13 Q3） | 公共 CSS 不碰 `html.dark` 与 `--el-*` 既有值；亮色令牌先定义、不启用 |
| augmentor web | 无主题属性，AntD 默认亮色 | 首期默认 `data-pct-theme="light"`、`data-pct-scene="ai"`；暗色令牌已定义，用户可在主题切换中启用（见 §13 Q3） | 公共 CSS 仅在 `[data-pct-theme]` 下生效，未启用时视觉与现状逐像素一致 |

**状态归属与持久化（必须）**

- 公共包只暴露无状态函数 `applyPctTheme(root, options)` 与 `readPctTheme(root)`；状态归属各项目现有 provider（oa4rust 复用 `createThemeProvider` 合并字段；laiyipao/augmentor 新增薄封装）。
- 持久化键：`localStorage["pct-theme"] = JSON.stringify({ theme, scene, motion, material, paused })`；oa4rust 既有主题键保持不动，只合并 `motion/material/paused` 字段；缺省字段按场景默认。
- 防闪：oa4rust 可在 `index.html` 最早处同步读 `pct-theme` 并写根属性；laiyipao 的 CSP `script-src 'self'` 禁止内联脚本，允许入口 `main.ts` 最早执行、接受至多一帧过渡；augmentor 在 `main.tsx` 渲染前执行。
- 系统偏好：`prefers-color-scheme` 只在用户未显式选择时决定默认 `theme`；`prefers-reduced-motion: reduce` 时**有效档位强制 0**（CSS `@media` 与 JS `matchMedia` 双保险，监听 `change` 实时切换），但保留用户存储的 `motion` 原值，系统偏好解除后恢复。
- 公共层不读写业务数据，不发网络请求，不写 Cookie。

**v5 统一主壳同步（§15）**：主壳持有 `localStorage["pct-theme"]` 权威状态，通过同源 `postMessage`（`pct-shell` v1）向三 PC 子应用下推 `data-pct-theme`／`data-pct-paused`，各子应用 `data-pct-scene` 固定自身归属（oa/game/ai）；两端 uni-app H5 仅读同源存储或复用同一协议，不应用 PC 专属玻璃层。详细消息契约见 [unified-pc-shell-contract.md](./unified-pc-shell-contract.md) §3.3。

### 3.3 场景皮肤槽位表（L2 覆写）

| 槽位 | OA 暗 | OA 亮 | 游戏暗 | 游戏亮（规划） | AI 暗 | AI 亮 |
|---|---|---|---|---|---|---|
| `--pct-accent-fill` | `#818CF8` | `#4F46E5` | `#FF6B35` | `#C2410C` | `#1677FF` | `#0958D9` |
| `--pct-accent-hover` | `#A5B4FC` | `#4338CA` | `#FF8659` | `#9A3412` | `#4096FF` | `#0747B8` |
| `--pct-on-accent` | `#0B1020` | `#FFFFFF` | `#1A0E07` | `#FFFFFF` | `#0B1020` | `#FFFFFF` |
| `--pct-accent-ink` | `#A5B4FC` | `#4338CA` | `#FF8659` | `#B93A08` | `#4096FF` | `#0958D9` |
| `--pct-accent-soft` | `rgba(129,140,248,.16)` | `rgba(79,70,229,.12)` | `rgba(255,107,53,.18)` | `rgba(194,65,12,.10)` | `rgba(22,119,255,.16)` | `rgba(22,119,255,.10)` |
| `--pct-accent-glow` | `rgba(129,140,248,.35)` | `rgba(79,70,229,.18)` | `rgba(255,107,53,.35)` | `rgba(194,65,12,.18)` | `rgba(22,119,255,.32)` | `rgba(22,119,255,.16)` |
| `--pct-accent-2` | `#22D3EE` | `#0E7490` | `#C9A7FF` | `#7C3AED` | `#8B5CF6` | `#6D3FE0` |
| `--pct-accent-2-ink` | `#22D3EE` | `#0E7490` | `#C9A7FF` | `#6D28D9` | `#A78BFA` | `#6D3FE0` |
| `--pct-aurora-opacity` | `.22` | `.16` | `.55` | `.38` | `.45` | `.32` |
| `--pct-glow-strength` | `.35` | `.25` | `.90` | `.55` | `.80` | `.50` |

说明：① 首期落地只启用 OA 暗/亮、游戏暗、AI 亮；AI 暗、游戏亮先定义后启用。② 表中 `accent-fill` 与既有语义主色一致（oa4rust `--brand` 暗 `#818cf8`／亮 `#4f46e5`；laiyipao `--lyp-accent #ff6b35`；augmentor AntD `colorPrimary #1677ff`），差异只在新增的 `accent-ink`／`on-accent` 等派生槽。③ 公共 `.pct-btn--primary` 在 AI 皮肤下用 `accent-fill #1677FF` + 深墨字 `#0B1020`（4.61:1）或亮色 `#0958D9` + 白字（6.16:1）；AntD 既有主按钮白字压 `#1677FF` 实测 4.10:1，属既有基线缺口，首期不改既有组件；公共 `.pct-*` 组件使用合规派生值，是否同步修复既有组件列 §13 Q4。

### 3.4 令牌真源与生成物

```
packages/shared-pc-theme/                  ← 用户批准后才创建（当前不存在）
├─ tokens/tokens.json                      ← 唯一真源（原语 + 语义 + 场景槽位 + 动效参数）
├─ tokens/tokens.css                       ← 由 tokens.json 生成；≤3KB gzip
├─ effects/effects.css                     ← 特效工具类与关键帧；≤5KB gzip
├─ effects/particles.js                    ← 可选：思考粒子簇/庆祝/极光 WebGL 动态加载；≤6KB gzip
├─ adapters/oa4rust/theme.css              ← 反向别名 + 最小 .pct-* 适配
├─ adapters/laiyipao/theme.css             ← 反向别名 + EP 变量映射（不碰受保护令牌）
├─ adapters/augmentor/theme.ts             ← AntD ConfigProvider theme 映射 + applyPctTheme
├─ charts/echarts-theme.json               ← ECharts 6 的 pct-dark / pct-light 主题定义
└─ README.md
```

- 生成规则：`tokens.json` 的每个语义令牌必须同时在 `dark` 与 `light` 中存在同名键；场景槽位只允许覆写 §3.3 表中列出的键（生成器白名单校验）。
- `tokens.css` 选择器固定为 `:root[data-pct-theme="dark"]`、`:root[data-pct-theme="light"]`、`:root[data-pct-theme="dark"][data-pct-scene="game"]` 等。
- 首期不提供公共 Vue/React 组件实现，不发布 npm，不改三项目 `package.json` 依赖与 lockfile（审计 §7.2、R15）。

### 3.5 三项目反向别名映射（摘要）

> 完整映射见审计 §7.3；此处只列接入时必须遵守的规则与关键行。方向固定为 **公共层 → 现有层**：`--pct-x: var(--现有变量)`，由公共 `.pct-*` 组件消费；现有组件继续消费原变量，零感知。

| 公共语义令牌 | oa4rust（`o2-design.css`） | laiyipao（`tokens.css`） | augmentor（AntD token） |
|---|---|---|---|
| `--pct-bg-base` | `--canvas` | `--lyp-bg` | `colorBgLayout` |
| `--pct-bg-subtle` | `--surface-2` | `--lyp-panel-2` | `colorFillAlter` |
| `--pct-surface` | `--surface` | `--lyp-panel` | `colorBgContainer` |
| `--pct-surface-hover` | `--bg-hover`（若存在，否则 `--surface-2`） | `--lyp-panel-3` | `colorFillSecondary`／`controlItemBgHover` |
| `--pct-text-primary` | `--ink` | `--lyp-text` | `colorText` |
| `--pct-text-secondary` | `--ink-secondary` | `--lyp-text-2` | `colorTextSecondary` |
| `--pct-text-tertiary` | `--ink-muted` | `--lyp-muted` | `colorTextTertiary` |
| `--pct-text-disabled` | `--ink-muted`（降透明版本由公共层提供） | `--lyp-dim` | `colorTextDisabled` |
| `--pct-border-hairline` | `--hairline` | `--lyp-border-soft` | `colorBorderSecondary` |
| `--pct-border-strong` | `--hairline`（加深版由公共层提供） | `--lyp-border` | `colorBorder` |
| `--pct-accent-fill` | `--brand`／`--color-primary` | `--lyp-accent` | `colorPrimary` |
| `--pct-accent-ink` | `--brand-strong` | `--lyp-accent-ink`（新增派生） | 公共层给定 |
| `--pct-accent-2` | `--ai-cyan` 近似 | `--lyp-ai-accent` | 公共层给定 |
| `--pct-on-accent` | `--on-brand` | 公共层给定（不映射 `--lyp-on-accent`） | `colorTextLightSolid` |
| `--pct-scrim` | `--overlay` | `--lyp-overlay` | `colorBgMask` |
| `--pct-focus-ring` | `--color-primary` 近似 | `--lyp-info-focus` | `colorPrimaryBorder` |
| `--pct-glass-bg` | `--bg-glass`／`--glass-bg` | `--lyp-glass-bg` | 公共层给定 |
| `--pct-glass-blur` | `--glass-blur` | `--lyp-glass-blur` | 公共层给定 |
| `--pct-font-sans` | `--font-sans` | `--el-font-family` | `fontFamily` |
| `--pct-radius-md`／`lg` | 公共层给定（现有 `--radius-*` 不动） | 公共层给定（现有 `--lyp-radius 10px` 不动） | `borderRadius` 系列派生 |
| `--pct-dur-*`／`--pct-ease-*` | `--duration-*`／`--ease-out` 近似 | `--lyp-motion-*` 近似 | `motionDuration*` |

**必须遵守的三条**

1. 适配器只允许定义 `--pct-*` 与 `.pct-*`；不得写入 `--lyp-*`、`--el-*`、`--canvas`、`--brand`、`--color-*`、`--ai-*` 的定义，不得改既有令牌的值。
2. 现有令牌与规范草案值不一致时（如 oa4rust 既有 `--brand` 与调研草案 `#5B8CFF` 不同、laiyipao 既有 `--lyp-radius: 10px` 与公共 `--pct-radius-md: 12px` 不同），以**现有令牌**驱动现有组件，公共 `.pct-*` 组件使用公共值；不强行拉齐，不制造视觉回归。
3. laiyipao 的 `--el-fire/ice/lightning/corrosion/kinetic` 及 `-soft/-ink`、`--lyp-glass-*`、`--lyp-motion-*` 被 `designTokens.contract` 直接读取，**一律不得改**；公共层只读取它们生成 `--pct-rarity-*`／`--pct-element-*` 的别名。

---

## 4. 色彩令牌

### 4.1 中性色（暗 / 亮）

| 令牌 | 暗色值 | 亮色值 | 用途 |
|---|---|---|---|
| `--pct-bg-base` | `#0A0D14` | `#F5F4F1` | 应用最底层背景（暖蓝黑／雾白纸感） |
| `--pct-bg-subtle` | `#0F131C` | `#EEECE7` | 侧栏、次级分区、表头等低对比底 |
| `--pct-bg-elevated` | `#151A25` | `#FFFFFF` | 抬升容器底（与 surface 相邻的浅层） |
| `--pct-surface` | `#161B27` | `#FFFFFF` | 内容卡、表格、表单、面板的实色面（骨） |
| `--pct-surface-hover` | `#1C2333` | `#F7F6F3` | 行/项悬停底 |
| `--pct-surface-active` | `#222B3D` | `#EFEDE8` | 选中/按下底（非主色选中） |
| `--pct-surface-solid` | `#161B27` | `#FFFFFF` | 玻璃回退面、`material=solid` 时的浮层底 |
| `--pct-text-primary` | `#F3F6FB` | `#16181D` | 标题、正文、关键数值（避免纯白/纯黑） |
| `--pct-text-secondary` | `#B6C1D4` | `#4B5160` | 次级正文、说明、表格次要列 |
| `--pct-text-tertiary` | `#8A97AD` | `#636A78` | 标签、占位符、元信息（仍须 ≥4.5:1） |
| `--pct-text-disabled` | `#5B6679` | `#A3A9B5` | 仅禁用态（WCAG 豁免；不得承载信息） |
| `--pct-border-hairline` | `rgba(255,255,255,.08)` | `rgba(22,24,29,.08)` | 分隔线、卡片描边、表格行线（装饰） |
| `--pct-border-strong` | `rgba(255,255,255,.14)` | `rgba(22,24,29,.16)` | 强调分隔、浮层边缘、图表坐标轴（装饰） |
| `--pct-border-control` | `#64748B` | `#7C8491` | **交互控件边界**（输入框、复选框、开关轨道、分段控件）≥3:1 |
| `--pct-scrim` | `rgba(4,6,10,.72)` | `rgba(22,24,29,.42)` | 模态/抽屉/命令面板背板遮罩；也是玻璃可读性的兜底 |

### 4.2 语义状态色

| 语义 | 令牌 | 暗色 | 亮色 | 实心底 `-fill`（暗／亮） | 其上文字 `--pct-on-*`（暗／亮） |
|---|---|---|---|---|---|
| 成功 | `--pct-success` | `#34D399` | `#15803D` | `#15803D`／`#15803D` | `#FFFFFF`／`#FFFFFF` |
| 警告 | `--pct-warning` | `#FBBF24` | `#B45309` | `#FBBF24`／`#B45309` | `#1A1203`／`#FFFFFF` |
| 危险 | `--pct-danger` | `#F87171` | `#DC2626` | `#DC2626`／`#DC2626` | `#FFFFFF`／`#FFFFFF` |
| 信息 | `--pct-info` | `#60A5FA` | `#1D4ED8` | `#1D4ED8`／`#1D4ED8` | `#FFFFFF`／`#FFFFFF` |

- `--pct-success` 等用于**文字/图标**；`--pct-success-fill` 等用于实心徽标/按钮底，配 `--pct-on-success` 等。
- 每个语义色另有 `-soft`（底 12–16% 透明）用于标签底与浅提示条；`-soft` 上的文字必须用对应 `-ink`（暗色取亮色值，亮色取深色值），不得把 `-fill` 直接当小字颜色。
- 状态永远「色 + 图标/文字」双编码（WCAG 1.4.1）。

### 4.3 场景强调色与共享光谱

- 场景槽位见 §3.3。**共享光谱**（用于极光、渐变、图表、庆祝粒子，不随场景改值，只随明暗改）：

| 令牌 | 暗色 | 亮色 | 主要用途 |
|---|---|---|---|
| `--pct-spectrum-cyan` | `#22D3EE` | `#0891B2` | 极光、流式光标、进度流光末端 |
| `--pct-spectrum-blue` | `#4F7CFF` | `#2F5FE8` | 极光主色、品牌渐变中段 |
| `--pct-spectrum-violet` | `#8B5CF6` | `#6D3FE0` | 生成态、史诗稀有度、进度流光 |
| `--pct-spectrum-pink` | `#F472B6` | `#DB2777` | 极光暖端、活动主题 |
| `--pct-spectrum-amber` | `#FBBF24` | `#D97706` | 传说稀有度、警告装饰 |

- **图表色板**（`--pct-chart-1..6`，ECharts 主题同源；按序分配，不循环调色）：

| 序号 | 暗色（对 `--pct-surface` 对比） | 亮色（对 `#FFFFFF` 对比） |
|---|---|---|
| 1 | `#5B8CFF`（5.44:1） | `#2F5FE8`（5.35:1） |
| 2 | `#22D3EE`（9.52:1） | `#0A768C`（5.27:1） |
| 3 | `#8B5CF6`（4.06:1，仅图形/非文字） | `#6D3FE0`（6.11:1） |
| 4 | `#F472B6`（6.50:1） | `#DB2777`（4.60:1） |
| 5 | `#FBBF24`（10.31:1） | `#B45309`（5.02:1） |
| 6 | `#34D399`（8.95:1） | `#15803D`（5.02:1） |

- **游戏皮肤专属**（仅 `data-pct-scene="game"`，从 laiyipao 既有五元素色派生）：`--pct-element-fire #FF6B35`、`--pct-element-ice #58A6FF`、`--pct-element-lightning #FFD33D`、`--pct-element-corrosion #7EE787`、`--pct-element-kinetic #C9A7FF`；稀有度 `--pct-rarity-common`（`--pct-text-secondary`）、`--pct-rarity-rare`（`#58A6FF`）、`--pct-rarity-epic`（`#C9A7FF`）、`--pct-rarity-legendary`（`#FFD33D`）。稀有度必须「色 + 图标 + 文字」三编码，不能只靠光晕颜色（§7.12）。

### 4.4 对比度实测读数（WCAG 2.x，静态实色底）

**中性文字**（对比度：暗对 `bg-base`／`surface`；亮对 `bg-base`／`surface`）

| 文字令牌 | 暗 · 对底 | 暗 · 对内容面 | 亮 · 对底 | 亮 · 对内容面 | 判定 |
|---|---|---|---|---|---|
| `--pct-text-primary` | 17.94 | 15.89 | 16.15 | 17.76 | AAA |
| `--pct-text-secondary` | 10.71 | 9.48 | 7.22 | 7.94 | AAA／AA |
| `--pct-text-tertiary` | 6.58 | 5.83 | 4.94 | 5.44 | AA（最小 4.94） |
| `--pct-text-disabled` | 3.35 | 2.97 | 2.15 | 2.36 | 仅禁用态，WCAG 豁免 |
| 悬停底上的 tertiary | — | 5.32（`surface-hover`） | — | 5.03（`surface-hover`） | AA |

**强调色与状态色**

| 组合 | 对比度 | 判定 |
|---|---|---|
| OA 暗：`#0B1020` 压 `#818CF8` | 6.35 | AA |
| OA 暗：`#A5B4FC` 文字对 `#161B27` | 8.63 | AAA |
| OA 暗：`#818CF8` 图形对 `#161B27` | 5.77 | ≥3 ✓ |
| OA 亮：白字压 `#4F46E5` | 6.29 | AA |
| OA 亮：`#4338CA` 文字对白 | 7.90 | AAA |
| 游戏暗：`#1A0E07` 压 `#FF6B35` | 6.67 | AA |
| 游戏暗：`#FF8659` 文字对 `#161B27` | 7.22 | AAA |
| 游戏亮（规划）：白字压 `#C2410C` | 5.18 | AA |
| AI 暗：`#0B1020` 压 `#1677FF` | 4.61 | AA（仅此组合） |
| AI 暗：`#4096FF` 文字对 `#161B27` | 5.76 | AA |
| AI 亮：白字压 `#0958D9` | 6.16 | AA |
| AI 亮：`#0958D9` 文字对白 | 6.16 | AA |
| AI 亮：白字压 `#1677FF`（既有 AntD 基线） | **4.10** | ✗ 未达 4.5；不用于公共 `.pct-btn--primary` |
| AI 亮：`#1677FF` 小字对白 | **4.10** | ✗ 文字改用 `--pct-accent-ink #0958D9` |
| 游戏暗：白字压 `#FF6B35`（laiyipao 既有 EP 主按钮） | **2.84** | ✗ 既有基线缺口；公共 `.pct-*` 用 `#1A0E07` 字，EP 主按钮是否改值列 §13 |
| 暗：success／warning／danger／info 对内容面 | 8.95／10.31／6.22／6.77 | AA+ |
| 亮：success／warning／danger／info 对白 | 5.02／5.02／4.83／6.70 | AA |
| 实心：白字压 `#15803D`／`#DC2626`／`#1D4ED8` | 5.02／4.83／6.70 | AA |
| 暗：`#1A1203` 压 `#FBBF24` | 11.12 | AAA |
| 焦点环：暗 `#8AB4FF`／亮 `#2F5FE8` 对内容面 | 8.24／5.35 | ≥3 ✓ |
| 控件边框：暗 `#64748B` 对 surface／base／hover | 3.62／4.08／3.30 | ≥3 ✓ |
| 控件边框：亮 `#7C8491` 对白／base／hover | 3.77／3.43／3.49 | ≥3 ✓ |
| 发丝线：暗 `.14` 白对 surface／亮 `.16` 墨对白 | 1.66／1.41 | ✗ 仅装饰，不得作控件边界 |
| 图表 1–6 对内容面（暗／亮最小值） | 4.06／4.60 | 图形 ≥3 ✓；`#8B5CF6` 不作文字 |

### 4.5 对比度规则（必须）

1. 正文与 14px 以下文字 ≥4.5:1；大字（≥24px 常规或 ≥18.66px 粗体）≥3:1；控件边界、图标、焦点环、图表图形 ≥3:1（WCAG 1.4.3、1.4.11）。
2. **三级文字不得混用材质**：`--pct-text-tertiary` 只允许出现在实色面或强玻璃（含 scrim）上；常规玻璃上只允许 primary／secondary。
3. 强调色作文字时只能用 `--pct-accent-ink`／`--pct-accent-2-ink`；`--pct-accent-fill` 与 `--pct-accent-2` 只作填充、图形、渐变与选中底。任何 `-soft` 底上的文字用对应 `-ink`。
4. 禁用态文字（`--pct-text-disabled`）不得承载唯一的关键信息；禁用控件旁应有可见说明或 `aria-describedby`。
5. 渐变文字只允许用于 ≥32px、字重 ≥700 的展示型标题或单个大数字，且渐变两端对底色的对比均 ≥4.5:1（暗 OA `#A5B4FC`→`#22D3EE`：8.63／9.52；亮 OA `#4338CA`→`#0E7490`：7.90／5.36）；其余场景用实色 `--pct-accent-ink`。渐变文字必须有实色回退（`color: var(--pct-accent-ink)` 在前，`background-clip: text` 在后）。
6. 新组件上线前必须把「前景 × 背景」组合补进 `pctTheme.contract.test.ts` 的对比度断言；玻璃组合以 §4.6 的最坏背板为基准。
7. `forced-colors: active` 时使用系统色（`Canvas`、`CanvasText`、`ButtonText`、`Highlight`），保留 1px 边框与焦点轮廓，不依赖背景图传达状态。

### 4.6 玻璃材质令牌与可读性契约

| 令牌 | 暗色 | 亮色 | 说明 |
|---|---|---|---|
| `--pct-glass-bg` | `rgba(18,24,36,.68)` | `rgba(255,255,255,.78)` | 常规玻璃底（顶栏、下拉、气泡、Tooltip） |
| `--pct-glass-bg-strong` | `rgba(14,19,30,.86)` | `rgba(255,255,255,.92)` | 强玻璃底（模态、抽屉、命令面板、Toast、AI 助手） |
| `--pct-glass-border` | `rgba(255,255,255,.10)` | `rgba(22,24,29,.10)` | 玻璃描边（装饰；控件边界另用 `--pct-border-control`） |
| `--pct-glass-highlight` | `rgba(255,255,255,.14)` | `rgba(255,255,255,.90)` | 顶部 1px 内高光（暗色细白线；亮色白高光+外描边） |
| `--pct-glass-blur` | `blur(18px) saturate(160%)` | 同左 | 仅静态使用，禁止逐帧动画 |
| `--pct-glass-shadow` | `0 24px 64px -16px rgba(0,0,0,.70), inset 0 1px 0 rgba(255,255,255,.10)` | `0 24px 64px -16px rgba(22,24,29,.18), inset 0 1px 0 rgba(255,255,255,.90)` | 浮层投影 |
| `--pct-glass-solid-fallback` | `#161B27` | `#FFFFFF` | 不支持 `backdrop-filter`、`prefers-reduced-transparency: reduce`、`material=solid`、`tier=lite` 时的底 |

**使用白名单与黑名单**

| 允许使用玻璃 | 材质档 | 允许文字层级 | 背板约束 |
|---|---|---|---|
| 顶栏、吸顶工具栏 | 常规玻璃 | primary、secondary | 下方只能是应用底/内容/极光，不得是亮色大图 |
| 下拉菜单、Popover、Tooltip、命令面板触发条 | 常规玻璃 | primary、secondary | 同上；下方若为媒体/白底图表，改用强玻璃 |
| 模态、确认框、抽屉、命令面板主体、Toast、AI 助手面板 | scrim + 强玻璃 | primary、secondary、tertiary | 任意内容，但必须先铺 `--pct-scrim` |
| **禁止**：内容卡、表格、表单容器、正文/长文、代码块、图表容器、登录表单卡、通知中心长列表 | — | — | 一律 `--pct-surface` 实色 |

**最坏背板定义与实测**

- 暗色最坏背板：应用底 `#0A0D14` 上叠加极光最亮态——`#4F7CFF` 55% 再叠 `#22D3EE` 35%，合成得 `#2B7AB4`。
- 亮色最坏背板：深色图片/媒体 `#16181D`（亮色玻璃下方可能出现的最暗内容）。

| 材质（暗） | primary | secondary | tertiary | 结论 |
|---|---|---|---|---|
| 常规玻璃 `.68` | 11.27 | 6.73 | 4.14 | primary／secondary ✓；tertiary ✗ 不允许 |
| 强玻璃 `.86` | 14.96 | 8.93 | 5.49 | 全部 ✓ |
| scrim `.72` + 强玻璃 `.86` | 16.79 | 10.02 | 6.16 | 全部 ✓（模态/命令面板标准组合） |

| 材质（亮） | primary | secondary | tertiary | 结论 |
|---|---|---|---|---|
| 常规玻璃 `.78` | 11.08 | 4.95 | 3.39 | primary／secondary ✓；tertiary ✗ 不允许 |
| 强玻璃 `.92` | 15.10 | 6.75 | 4.62 | 全部 ✓ |
| scrim `.42` + 强玻璃 `.92` | 15.14 | 6.77 | 4.63 | 全部 ✓（模态/命令面板标准组合） |

- 降级顺序（必须）：`@supports not ((backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px)))` → `--pct-glass-solid-fallback` + `--pct-shadow-3`；`@media (prefers-reduced-transparency: reduce)` → 同上；`[data-pct-material="solid"]`、`[data-pct-tier="lite"]` → 同上。降级后原玻璃上文字对比只会更高（对实色面全部 ≥4.5）。
- 液态折射（FX-03）只允许作为强玻璃的**小面积增强**（命令面板边缘高光、AI 助手胶囊、登录徽标），`@supports (backdrop-filter: url(#pct-liquid-refract))` 且 `prefers-reduced-transparency: no-preference` 才生效，其余一律回退常规强玻璃。

### 4.7 渐变令牌

| 令牌 | 值（暗／亮） | 允许用途 | 禁止用途 |
|---|---|---|---|
| `--pct-gradient-aurora` | 暗 `linear-gradient(120deg,#22D3EE 0%,#4F7CFF 32%,#8B5CF6 64%,#F472B6 100%)`；亮 `linear-gradient(120deg,#0891B2 0%,#2F5FE8 32%,#6D3FE0 64%,#DB2777 100%)` | 极光光斑着色、庆祝粒子取色、图表面积渐变 | 直接铺在文字或表单容器下 |
| `--pct-gradient-brand` | `linear-gradient(135deg, var(--pct-accent-fill) 0%, var(--pct-accent-2) 100%)`（各皮肤按 §3.3 自动不同） | 登录/空态主按钮、KPI 顶部 2px 光条、活跃进度条 | 大面积内容卡底、表格行、正文背景 |
| `--pct-gradient-generative` | 暗 `linear-gradient(135deg,#8B5CF6 0%,#22D3EE 100%)`；亮 `linear-gradient(135deg,#6D3FE0 0%,#0E7490 100%)` | 仅 AI 皮肤：思考态光环、流式 shimmer 边缘、生成占位扫光 | OA/游戏皮肤；实心按钮底（其上文字难达标） |
| `--pct-gradient-text` | `linear-gradient(120deg, var(--pct-accent-ink) 0%, var(--pct-accent-2-ink) 100%)` | ≥32px/700 的展示标题或单个大数字（配实色回退） | 正文、标签、按钮文字 |
| `--pct-gradient-surface` | `linear-gradient(160deg, var(--pct-accent-soft) 0%, transparent 60%)` | KPI 卡、AI 面板、Hero 卡的极浅色面洗染（叠在实色面上） | 替代实色底（必须先有 `--pct-surface`） |
| `--pct-aurora-blobs` | 四团径向渐变（见 §6.5 `.pct-aurora::before`），供极光 Hero 使用 | 极光 Hero 背景光斑 | 文字下直接铺设 |
| `--pct-gradient-progress` | `linear-gradient(90deg, var(--pct-spectrum-blue) 0%, var(--pct-spectrum-cyan) 55%, var(--pct-spectrum-violet) 100%)` | 长任务进度条、步骤条活段、AI 生成进度 | 常规进度（用 `--pct-accent-fill`） |
| `--pct-gradient-shimmer` | `linear-gradient(100deg, transparent 20%, var(--pct-shimmer-shine) 50%, transparent 80%)` | 骨架屏、生成占位扫光 | 按钮/输入框/表格行的持续扫光 |
| `--pct-shimmer-shine` | 暗 `rgba(148,163,184,.16)`；亮 `rgba(22,24,29,.06)` | 同上 | 高亮闪烁（必须低对比，≤1.6s 周期） |

- 渐变上的文字：`--pct-gradient-brand`／`--pct-gradient-generative` 上只放 ≥16px/600 的 `--pct-on-accent` 文字，且渐变两端都必须与文字 ≥4.5:1；达不到时改用实色 `--pct-accent-fill` 底。`--pct-gradient-brand` 在 AI 皮肤（蓝→紫）上仅用于图形与光条，不承载小字。
- 极光光谱是「光」，不是「色块」：任何渐变都必须能通过 `prefers-reduced-motion` 静止保留、通过 `material=solid` 退成实色或极浅色面洗染。

---

## 5. 几何、栅格、阴影与字体

### 5.1 8px 栅格与间距

- 主栅格 8px；4px 为半格（仅用于图标与紧凑控件内部）；2px 只允许用于发丝级间距（如标签与文字的贴合）。
- 栅格令牌：`--pct-grid-unit: 8px`；间距令牌：`--pct-space-0 0`、`--pct-space-0-5 2px`、`--pct-space-1 4px`、`--pct-space-1-5 6px`、`--pct-space-2 8px`、`--pct-space-3 12px`、`--pct-space-4 16px`、`--pct-space-5 20px`、`--pct-space-6 24px`、`--pct-space-8 32px`、`--pct-space-10 40px`、`--pct-space-12 48px`、`--pct-space-16 64px`。
- 常用节奏：卡片内边距 16／20／24px（紧凑／默认／宽松）；页面内容区外边距 24px（窄屏 16px）；区块间距 24–32px；表单项垂直间距 16px；按钮组间距 8px；图标与文字间距 6–8px。
- 布局必须使用 `gap` 而非外边距叠加；不得用「魔法数字」偏离 4px 网格（既有组件不动，新增 `.pct-*` 必须遵守）。

### 5.2 圆角

| 令牌 | 值 | 用途 |
|---|---|---|
| `--pct-radius-xs` | `6px` | 复选框、小标签、键盘按键帽、迷你徽标 |
| `--pct-radius-sm` | `8px` | 小号按钮/输入框、菜单项、Tooltip |
| `--pct-radius-md` | `12px` | 默认按钮、输入框、下拉框、分段控件、KPI 小卡 |
| `--pct-radius-lg` | `16px` | 内容卡、面板、Toast、命令面板分组卡 |
| `--pct-radius-xl` | `20px` | 模态、命令面板、AI 助手面板、抽屉外角 |
| `--pct-radius-2xl` | `28px` | Hero 容器、登录卡、活动大卡 |
| `--pct-radius-full` | `9999px` | 状态胶囊、头像、圆点、开关轨道、分段滑块 |

嵌套圆角规则：内层圆角 = 外层圆角 − 内边距（最小 6px）；按钮内嵌图标不使用独立圆角。既有 oa4rust `--radius-*`、laiyipao `--lyp-radius 10px` 不因本规范改值。

### 5.3 尺寸令牌

| 令牌 | 值 | 说明 |
|---|---|---|
| `--pct-control-sm`／`md`／`lg` | `28px`／`32px`／`40px` | 按钮、输入、选择器高度；图标按钮 32×32（小号 28×28） |
| `--pct-row-compact`／`default`／`relaxed` | `36px`／`40px`／`48px` | 表格行高；悬停不得改变行高；OA 默认 36–40，游戏/AI 默认 40–44 |
| `--pct-topbar-h` | `56px` | 顶栏（与 oa4rust 现有 56px 一致） |
| `--pct-sidebar-w`／`--pct-sidebar-collapsed-w` | `240px`／`64px` | 侧栏（oa4rust 现有 240/64） |
| `--pct-bottombar-h` | `56px` | 移动端底栏（≤768px 显示） |
| `--pct-content-max` | `1600px` | 页面内容最大宽（oa4rust 现有 1600px） |
| `--pct-modal-sm`／`md`／`lg`／`xl` | `480px`／`640px`／`800px`／`960px` | 模态宽度；移动端 100% − 32px |
| `--pct-drawer-w` | `480px` | 右侧抽屉（oa4rust `.o2-drawer-panel` 现有 480px） |
| `--pct-command-w` | `680px` | 命令面板宽（640–720 区间中值），距顶 15vh |
| `--pct-icon-sm`／`md`／`lg` | `16px`／`20px`／`24px` | 线性图标 `stroke-width` 1.8（沿用 oa4rust 现有命令图标） |
| `--pct-focus-width`／`--pct-focus-offset` | `2px`／`2px` | 焦点环 |
| `--pct-hit-min`／`--pct-hit-comfort` | `24px`／`32px` | 指针目标下限（WCAG 2.5.8）／推荐值 |
| `--pct-scroll-padding-top` | `72px` | 锚点与 `scrollIntoView` 预留，避免焦点被粘性顶栏遮挡（WCAG 2.4.11） |

### 5.4 阴影、光晕与层级

| 令牌 | 暗色 | 亮色 | 用途 |
|---|---|---|---|
| `--pct-shadow-1` | `inset 0 1px 0 rgba(255,255,255,.04), 0 1px 2px rgba(0,0,0,.40)` | `0 1px 2px rgba(22,24,29,.06)` | 实色卡、表格容器 |
| `--pct-shadow-2` | `0 12px 32px -12px rgba(0,0,0,.60)` | `0 8px 24px -8px rgba(22,24,29,.12)` | 下拉、Popover、Toast |
| `--pct-shadow-3` | `0 24px 64px -16px rgba(0,0,0,.70)` | `0 24px 64px -16px rgba(22,24,29,.18)` | 模态、命令面板、AI 助手、solid 回退浮层 |
| `--pct-shadow-glass` | `var(--pct-glass-shadow)` | 同左 | 玻璃浮层（内高光 + 投影） |
| `--pct-glow-accent` | `0 0 calc(24px * var(--pct-glow-strength)) var(--pct-accent-glow)` | 同结构 | 主按钮 hover、选中卡、活状态；仅少量元素 |
| `--pct-glow-generative` | `0 0 calc(32px * var(--pct-glow-strength)) rgba(139,92,246,.38)` | 同结构 | 仅 AI 运行态思考光环、生成进度 |
| `--pct-shadow-focus` | `0 0 0 3px var(--pct-focus-ring-soft)`（`color-mix` 或 rgba 20%） | 同结构 | 焦点环外扩（可选，与 outline 不叠加使用） |

- 暗色阴影靠深投影 + 1px 内高光表现层次；亮色阴影更轻、更短，靠 1px 外描边与留白分层。禁止给大段内容加发光（glow 只用于小面积活元素）。
- `z-index` 令牌（公共 `.pct-*` 浮层默认；适配器可映射到项目既有层级）：`--pct-z-sticky 200`、`--pct-z-dropdown 300`、`--pct-z-overlay 900`、`--pct-z-modal 1000`、`--pct-z-command 1050`、`--pct-z-toast 1100`、`--pct-z-skip 1200`。同一层级内后渲染者在上；禁止用 99999 类魔法值。

### 5.5 字体与排版

**字体族（零网络请求：只写字体栈，不 `@font-face` 外链、不引中文 webfont）**

| 令牌 | 值 | 用途 |
|---|---|---|
| `--pct-font-sans` | `"Geist","Inter",system-ui,-apple-system,"Segoe UI","PingFang SC","Hiragino Sans GB","Microsoft YaHei","Noto Sans SC",sans-serif` | 全部 UI 正文、标签、按钮、表格 |
| `--pct-font-display` | `"Geist Serif","Noto Serif SC","Songti SC",Georgia,serif` | 仅品牌大标题：登录、报告封面、活动、发布说明 |
| `--pct-font-mono` | `"Geist Mono",ui-monospace,SFMono-Regular,Menlo,Consolas,monospace` | 数字、ID、版本号、Token 计数、代码 |
| `--pct-font-pixel` | `"Geist Pixel","Geist Mono",monospace` | 仅 ≤14px 拉丁大写微标签（版本号、模型指标、战绩、Token），中文不适用 |

**字号阶梯**（桌面基准；`--pct-fs-*` 为字号，行高由 `--pct-lh-*` 或配套值给出）

| 令牌 | 字号／行高 | 字重 | 典型用途 |
|---|---|---|---|
| `--pct-fs-xs` | `12px／16px` | 500 | 表头大写标签、徽标、辅助说明、快捷键帽 |
| `--pct-fs-sm` | `13px／18px` | 400／600 | OA 高密度正文、表格单元格、小号按钮 |
| `--pct-fs-base` | `14px／22px` | 400／500／600 | 默认正文、按钮、输入、菜单项（三端基准） |
| `--pct-fs-md` | `16px／24px` | 500／600 | 卡片标题、大号按钮、强调正文 |
| `--pct-fs-lg` | `20px／28px` | 600 | 区块标题、KPI 次值 |
| `--pct-fs-xl` | `24px／32px` | 600／700 | 页面标题、KPI 主值 |
| `--pct-fs-2xl` | `32px／40px` | 700 | 报告/活动标题、大 KPI |
| `--pct-fs-3xl` | `40px／48px` | 700 | 登录/活动 Hero 标题 |
| `--pct-fs-display` | `56px／60px` | 700 | 仅登录/发布 Hero 大标题（移动端降为 40/48） |

- 字重只用 400／500／600／700；暗色大标题字重可降一档（避免光晕膨胀感）。中文标题字距 0；拉丁大标题 `letter-spacing: -0.02em`；像素/大写微标签 `letter-spacing: .06em`。
- 数字一律 `font-variant-numeric: tabular-nums`；KPI、倒计时、进度百分比、表格数值列使用等宽数字或 `--pct-font-mono`，并预留最小宽度防止滚动时抖动。
- 中文标题 `text-wrap: balance`，正文 `text-wrap: pretty`；正文行高 1.5–1.6，标题 1.2–1.35；长文最大行宽约 68ch。
- 字体加载：不下载任何字体文件；`Geist*` 命中本机时生效、否则系统回退，因此字体切换不产生 CLS（无 `font-display` 等待）。若未来自托管，必须子集化 + `font-display: swap` + `size-adjust`/`ascent-override` 并单独评审（审计 R17）。
- 现有 oa4rust `--font-sans: Inter,"PingFang SC","Microsoft YaHei",sans-serif` 保留不动；公共 `.pct-*` 组件用 `--pct-font-sans`。

---

## 6. 动效规范

### 6.1 动效三层模型

所有动效先归层，再谈档位。层决定「它是什么、该不该停」，档位决定「此刻允不允许、允许到多强」。

| 层 | 定义 | 触发 | 典型效果（FX 编号见 §6.4） | 时长 | 暂停（`data-pct-paused`）语义 | `reduce` 语义 | 预算要点 |
|---|---|---|---|---|---|---|---|
| **A 常驻氛围层**（Ambient） | 无需用户输入、随界面存在而持续或反复出现的材质、光、活状态；也包含静态的骨与排版表情 | 页面/组件可见、任务运行中 | 实色卡与发丝线（01）、玻璃（02）、液态折射（03）、极光 Hero（04）、WebGL 丝带（05）、冰晶（06）、发丝线表格（08）、状态脉冲点（14）、进度流光/旋转渐变描边（15）、流式 shimmer/光标（16）、粒子簇思考态（17）、视差（23）、Geist Serif（26）、Geist Pixel（27） | 循环 1.2–24s；过渡 100–600ms | **冻结**：`animation-play-state: paused` 保持当前帧；Canvas/WebGL 引擎 `pause()`；数据更新与必要状态反馈照常 | **关闭**：不启动动画与 Canvas/WebGL，直接呈现静态最终态（静止渐变、静态点、静态文本） | 同一视口持续动画主角 ≤1；Canvas ≤1；只动 transform/opacity；离屏/隐藏即停 |
| **B 交互反馈层**（Interaction feedback） | 由指针、键盘、焦点、路由或开关触发，帮助确认「发生了什么」 | hover／press／focus／选中／打开／关闭／路由切换 | 命令面板（07）、Spotlight hover（09）、卡片 3D tilt（10）、按钮微交互（11）、稀有度光晕（19）、视图过渡（20）、滚动驱动渐显/阅读进度（21）、滚动叙事（22）、粘性顶栏滚动隐藏（24） | 80–280ms（退场约 70%）；Spotlight/tilt 跟手但 ≤100ms 缓动 | **不冻结**（属必要反馈）；Spotlight/tilt 在暂停时禁用 | **仅保留 ≤100ms 的颜色/透明度变化**，取消位移、缩放、旋转、抖动、磁吸、tilt、视差 | 只动 transform/opacity/color/border-color；禁止动画 width/height/top/left |
| **C 数据动效层**（Data motion） | 让数据的变化、加载与结果「可读」：从旧值到新值、从无到有、从进行到完成 | 首次加载、单次结果返回、轮询更新、事件达成 | 数字滚动（12）、骨架 shimmer（13）、Confetti/光爆（18）、ECharts 主题与过渡（25） | 600–1200ms；更新过渡 300ms | **不冻结**；数值必须继续更新（实时性优先），仅装饰性扫光可停 | **直接呈现最终值/最终图表**；骨架静止；无庆祝粒子 | 首次/单次结果才播；轮询刷新不重播；tabular-nums 防抖动；流式只更新阶段播报 |

**判定口诀**：没有输入也在动的 → A；因输入而变、变完就停的 → B；因为数据变了才动的 → C。一个效果可以跨层（如进度流光 A + 数值更新 C），按「各自的层」分别适用暂停与降级语义。

### 6.2 强度档位 L0–L3

| 能力 | L0 静止 | L1 静谧 | L2 律动 | L3 生成／展演 |
|---|---|---|---|---|
| A 层 | 静态实色面/静态渐变；无任何循环动画 | 静态玻璃 + 静态极光色斑（无漂移）；无持续动画 | L1 + 极光漂移 24s、状态脉冲点、进度流光、旋转渐变描边（输入聚焦/运行中） | L2 + 思考粒子簇、流式 shimmer/光标、小面积液态折射（仅 Chromium）、WebGL 丝带/流体（仅登录/活动）、极光漂移可叠加 |
| B 层 | 仅颜色/透明度 ≤100ms | + 浮层淡入与 ≤8px 位移、按压缩放 ≥.98、Spotlight（仅精确指针 hover）、一次性的页面/卡片入场 | + 卡片 3D tilt ≤4°、轻弹性（`--pct-ease-spring` 仅小元素）、视图过渡 | 同 L2 + 液态边缘光、输入框旋转渐变描边、品牌按钮光晕 |
| C 层 | 数值直更、图表直接更新、骨架静态 | + 首次数字滚动、首次图表入场 600–700ms、低对比骨架 shimmer 1.4s、勾号描边 | + 进度流光与阶段过渡、图表更新 300ms、单次庆祝 ≤1.2s、稀有度静态光晕 | + 生成占位光谱扫光、步骤条流光、confetti/光爆、图表入场错峰 ≤320ms |
| 典型场景 | 系统 `reduce`；用户手动选 L0；`tier=lite` | **OA 默认**；游戏配置表单区（`zone=calm`）；AI 静止浏览 | **游戏后台默认**；AI 用户手动升档；OA 登录页一次性 | 游戏发布/达成（`zone=expressive`）；AI 运行态（`zone=run`）；登录/活动 Hero 局部 |

**规则**

1. **场景默认**：`oa → L1`、`game → L2`、`ai → L1`。未显式设置 `data-pct-motion` 时按场景默认；`data-pct-motion` 显式值优先于场景默认；`prefers-reduced-motion: reduce` 下有效档位强制 `0`（CSS 与 JS 双保险），用户存储值不变。
2. **分区上限**：`data-pct-zone="calm"` 把子树上限压到 L1（游戏配置表单、OA 工作区、AI 设置区）；`data-pct-zone="expressive"` 允许单次庆祝到 L3；`data-pct-zone="run"` 允许运行态 A 层 L3，任务结束必须移除该属性或回落。
3. **只许局部升档，不许全局常驻 L3**：L3 的 A 层能力只能挂在运行态/品牌时刻的局部子树；工作区表格、表单、配置区永不进入 L3。
4. **低端自动降级**：`navigator.deviceMemory ≤ 4` 或 `hardwareConcurrency ≤ 4` 或 `navigator.connection.saveData` 为真时，JS 可设置 `data-pct-tier="lite"`：材质退实色、档位上限 L1、DPR 上限 1.5、不启动 Canvas/WebGL。
5. **场景上限由规范给出，用户选择优先**：用户显式选 L0–L3 时覆盖场景默认（L3 仅在 `zone=expressive/run` 或登录 Hero 生效）；`solid` 材质独立于档位，任何档位都可选。
6. **动画默认静态**：CSS 中所有氛围关键帧只写在 `@media (prefers-reduced-motion: no-preference)` 内，且必须被 `[data-pct-motion="0"]`、`[data-pct-paused="true"]`、`[data-pct-material="solid"]`（仅材质类）、`@media (prefers-reduced-motion: reduce)` 正确覆盖；JS 增强（粒子/WebGL）在启动前同时检查 `matchMedia('(prefers-reduced-motion: reduce)')` 与有效档位。

### 6.3 时长、缓动与错峰令牌

| 令牌 | 值 | 用途 |
|---|---|---|
| `--pct-dur-1` | `100ms` | 按压 `scale(.98)`、hover/选中颜色、焦点环出现 |
| `--pct-dur-2` | `160ms` | Tooltip/Toast、浮层退场（约为主时长 70%）、小元素状态切换 |
| `--pct-dur-3` | `240ms` | 下拉/Popover、命令面板、模态、页面内容淡入、错误轻抖 |
| `--pct-dur-4` | `360ms` | 抽屉、视图过渡（圆形扩散 260–360ms）、勾号描边 |
| `--pct-dur-5` | `600ms` | Hero 渐显、图表入场、数字滚动下限（600–900ms） |
| `--pct-dur-celebrate` | `900ms` | 庆祝主时长（总时长 ≤1.2s） |
| `--pct-dur-ambient` | `24s` | 极光漂移一个周期（alternate 往返） |
| `--pct-stagger` | `40ms` | 列表/表单错峰步长，总错峰 ≤320ms（最多 8 项） |
| `--pct-ease-out` | `cubic-bezier(0.22, 1, 0.36, 1)` | 进入、展开、大多数反馈（默认缓动） |
| `--pct-ease-in` | `cubic-bezier(0.4, 0, 1, 1)` | 退出、收起 |
| `--pct-ease-in-out` | `cubic-bezier(0.65, 0, 0.35, 1)` | 位移往返、极光漂移、滚动驱动 |
| `--pct-ease-spring` | `cubic-bezier(0.34, 1.56, 0.64, 1)` | 仅游戏/AI 小元素弹性（徽标、光球），OA 与表单禁用 |
| `--pct-motion-scale` | `1`（reduce 时 `0`） | JS 增强读取的强度系数；`0` 表示只输出最终态 |

**硬规则**：进入用 `ease-out`，退出用 `ease-in` 且时长约为进入的 70%；同一元素不同时叠加「hover 放大 + 按压缩放」（按压优先）；错峰只用于首次进入，不用于轮询刷新；`animation` 不得与 `transition` 同时作用于同一属性。

### 6.4 特效清单（28 项，含场景适配、预算与降级）

图例：场景列顺序为 **OA／游戏／AI**；`●` 推荐（对应场景默认档位即可用）、`◐` 限定（需更高档位、特定区域或特定条件）、`○` 不推荐／不启用。优先级：`P0` 为 t4 示例必须实现，`P1` 为应当实现，`P2` 为可选/规划。

#### A. 常驻氛围层（含静态材质、骨与排版表情）

| ID | 特效 | OA／游戏／AI | 优先级 | 技术实现 | 预算、降级与无障碍要点 |
|---|---|---|---|---|---|
| FX-01 | 实色卡 + 发丝线 + 暖中性底 | ●／●／● | P0 | `--pct-surface` + 1px `--pct-border-hairline` + `--pct-shadow-1`；底 `--pct-bg-base` | 零动画；卡内文字全部对实色面验算（§4.4）；发丝线不作控件边界 |
| FX-02 | 磨砂玻璃浮层 | ●／●／● | P0 | `backdrop-filter: var(--pct-glass-blur)`；常规/强两档（§4.6） | 仅浮层白名单；不支持/`reduce-transparency`/`solid`/`lite` → `--pct-glass-solid-fallback`；不逐帧动画 blur；同屏玻璃浮层 ≤3 且不压长列表滚动区 |
| FX-03 | 液态折射 | ○／◐／◐ | P1 | SVG `feTurbulence` + `feGaussianBlur` + `feDisplacementMap` 滤镜，`@supports (backdrop-filter: url(#pct-liquid-refract))` 下叠加 | 仅 Chromium；仅强玻璃小面积边缘（命令面板高光、AI 胶囊、登录徽标）；默认关或仅 L3；`prefers-reduced-transparency: reduce` 禁用；回退常规强玻璃 |
| FX-04 | 极光 Hero 背景 | ◐／●／● | P0 | 四团径向渐变 + `filter: blur(44px) saturate(135%)` + 噪点 2–4% overlay；`@keyframes pct-aurora-drift` 24s alternate 只动 `transform` | OA 仅登录/空态（L1 静态，一次性 L2 可漂移）；游戏活动 Hero、AI 登录/运行态可漂移；`--pct-aurora-opacity` 控强度；同屏 ≤1；reduce → 静态渐变；暂停 → `animation-play-state: paused` |
| FX-05 | WebGL 丝带/流体 | ○／◐／◐ | P1 | 原生 WebGL2/OGL 小场景，`import()` 动态加载；Canvas 2D 粒子为轻量替代 | 仅登录/活动 Hero；必须先渲染 CSS 极光静态海报，JS 就绪后淡入替换；`lite`/reduce/L0 不加载；`webglcontextlost` 回退海报；显存与上下文卸载时释放；首帧不造成布局跳动 |
| FX-06 | 程序化冰晶/体积折射 | ○／◐／○ | P2 | Canvas/WebGL 低配母题（仅登录） | 规划项；默认不实现；任何情况下不进入工作区；有静态替代 |
| FX-08 | 发丝线表格 | ●／●／● | P0 | 1px 行线 `--pct-border-hairline`，无斑马纹；表头 `--pct-bg-subtle` | 行高 36/40/48 不随 hover 改变；数值列右对齐等宽数字；选中态「色 + 3px 左内条 + 勾选/aria-selected」多编码 |
| FX-14 | 状态脉冲点 | ◐／●／● | P0 | 8px 圆点 + 外环 `@keyframes pct-pulse` 1.8–2.4s（opacity/scale） | 必须配文字状态（运行中/在线）；L2+ 才脉冲，L0/L1 静态；reduce → 静态；暂停 → 冻结当前帧；颜色不是唯一信号 |
| FX-15 | 进度流光／旋转渐变描边 | ◐／●／● | P0 | 进度条：`--pct-gradient-progress` 叠加平移高光；描边：`@property --pct-angle` + `conic-gradient` + `mask` 只转角度 | 仅长任务/导入导出/运行态/输入聚焦；OA 仅导入导出与长任务；`@property` 不支持 → 静态 `--pct-accent-fill` 边框；reduce → 静态填充 + 文字百分比；进度必须来自真实事件，不伪造百分比 |
| FX-16 | 流式 shimmer／逐字光标 | ○／○／● | P0 | 文本块追加 + 2px×1em 光标；生成占位用 `--pct-gradient-shimmer` 扫光 | AI 专属；光标闪烁 ≤1Hz 或呼吸；容器预留高度/滚动锚定防抖动；不逐 token 播报，只播报阶段；停止后保留内容并标注「已停止」；reduce → 静态块光标/静态占位 |
| FX-17 | 粒子簇思考态 | ○／◐／● | P0 | Canvas 2D，96–160px 直径，200–600 粒子噪声场 → 聚拢成核 → 呼吸；下方文字「正在分析数据质量… 2/5」+ 停止按钮 | AI 运行态主角（`zone=run`，L3）；单帧脚本 ≤3ms、DPR ≤2、离屏/隐藏暂停、卸载释放；reduce/L0/暂停 → 静态光球或冻结帧；canvas `aria-hidden="true"`，状态由文字与 `aria-live` 传达 |
| FX-23 | 视差 | ○／◐／○ | P2 | 仅 Hero 层 ≤8px 位移，精确指针 + L2+ | 默认关闭；不进工作区；reduce 禁用；不劫持滚动 |
| FX-26 | Geist Serif 大标题 | ◐／●／● | P0 | `--pct-font-display` 仅用于登录/报告封面/活动/发布说明 | 不下载字体；中文回退宋体/系统；不进密集表格与配置区；标题字重暗色可降一档 |
| FX-27 | Geist Pixel 微标签 | ◐／●／● | P0 | `--pct-font-pixel`，≤14px 拉丁大写，`letter-spacing: .06em` | 仅版本号、模型指标、战绩、Token 计数；中文不适用；对比度按小字 ≥4.5:1 |

#### B. 交互反馈层

| ID | 特效 | OA／游戏／AI | 优先级 | 技术实现 | 预算、降级与无障碍要点 |
|---|---|---|---|---|---|
| FX-07 | 命令面板 ⌘K | ●／●／● | P0 | 共享核心：scrim + 强玻璃面板 680px、`role="dialog"` + combobox/listbox、`Ctrl/⌘K` 全局唤起 | 详见 §7.8；打开聚焦 <100ms；进入 200ms；>50 项虚拟滚动；防抖 60–80ms；焦点陷阱与归还；`reduce` 仅淡入；L0 亦可用（无动效） |
| FX-09 | Spotlight hover | ◐／●／● | P1 | 指针坐标写入 `--pct-mx/--pct-my`，`radial-gradient(400px at …)` 只改 opacity | 仅 KPI 卡、快捷入口、活动卡；精确指针（`hover:hover and pointer:fine`）+ L1+；触屏与 reduce 关闭；不做点击涟漪；指针离开淡出 160ms |
| FX-10 | 卡片 3D tilt | ○／◐／◐ | P1 | `perspective(800px) rotateX/Y ≤4°`，spring 仅小元素 | L2+ 且精确指针；不进表格、表单、配置卡；位移幅度 ≤4°、≤6px；reduce/L0 禁用；键盘焦点不触发 |
| FX-11 | 按钮微交互 | ●／●／● | P0 | 颜色/背景 100ms；`:active` `scale(.98)` 100ms；主按钮 hover 可加 `--pct-glow-accent` | OA 仅颜色与轻位移（无 glow 或极弱）；游戏/AI 可加 glow；不放大 hover；loading 保持宽度；`:focus-visible` 用 outline 不靠 box-shadow |
| FX-19 | 稀有度光晕 | ○／●／○ | P1 | 静态外发光 `box-shadow` + 内描边；hover 增强 `--pct-glow-strength` | 游戏专属；色 + 图标 + 文字三编码；不做彩虹循环光；L1 时静态保留；`solid` 下可保留静态光晕（不是玻璃） |
| FX-20 | 视图过渡 | ●／●／● | P0 | 主题切换圆形扩散 `document.startViewTransition` 260–360ms；路由内容淡入 +4px 200–280ms | `@supports (view-transition-name: none)` 渐进增强，否则瞬时；不做全屏旋转缩放；reduce → 瞬时或纯淡入；不阻塞交互；不用于数据刷新 |
| FX-21 | 滚动驱动渐显／阅读进度 | ◐／●／◐ | P1 | `IntersectionObserver` 一次性渐显；阅读进度条用 `animation-timeline: scroll()`，必须 `@supports (animation-timeline: scroll())` 且默认即最终态 | 仅登录/长文档/发布说明/活动；OA 仅文档长页与 Wiki；工作区表格不用；不支持时内容直接可见（禁止默认透明导致内容消失）；reduce → 全部静态可见 |
| FX-22 | 滚动叙事 | ○／◐／○ | P2 | 仅营销/登录/活动页分节渐显 + 局部 sticky 标题 + 一个持续主角 | 不劫持滚动、可跳过、3 秒内可理解核心信息；reduce → 静态分节；不进后台工作区 |
| FX-24 | 粘性顶栏滚动隐藏 | ◐／◐／◐ | P1 | `animation-timeline: scroll()` + `scroll-state(scrolled)` 或 JS 滚动方向检测；焦点进入即显现 | 默认常驻（向下滚动隐藏、向上显现）；`@supports` 渐进增强；键盘焦点进入顶栏立即显示；reduce → 常驻；不隐藏正在显示的下拉/通知；顶栏高度 56px 计入 `--pct-scroll-padding-top` |

#### C. 数据动效层

| ID | 特效 | OA／游戏／AI | 优先级 | 技术实现 | 预算、降级与无障碍要点 |
|---|---|---|---|---|---|
| FX-12 | 数字滚动 | ◐／●／● | P0 | `requestAnimationFrame` 600–900ms，`ease-out`，等宽数字；最终值立即写入 DOM 文本，动画只改显示帧 | 仅首次加载或单次结果；轮询刷新直接更新不滚动；OA 仅首次进入 KPI/单次结果；reduce/L0 → 直更；屏幕阅读器读最终值（动画容器 `aria-hidden` + 隐藏最终值或 `aria-live` 仅播报一次）；数字宽度用 `min-width`/tabular-nums 防抖 |
| FX-13 | 骨架 shimmer | ●／●／● | P0 | `--pct-skeleton-base` + `--pct-gradient-shimmer` 1.4s linear infinite，低对比 | 骨架块形状/高度与真实内容一致；容器 `aria-busy="true"` + 视觉隐藏「加载中」；骨架本身 `aria-hidden`；reduce/暂停/L0 → 静态底；不对已有内容反复闪回骨架 |
| FX-18 | Confetti／光爆 | ○／●／◐ | P0 | Canvas 2D 或 DOM 粒子单次爆发 600–1200ms，取当前皮肤光谱；可关 | 游戏：发布成功/达成（`zone=expressive`，L2+）；AI 默认仅轻量 glow+勾号，庆祝可选；OA 不启用；单次、不频闪、不遮挡操作、不锁滚动；reduce/L0/暂停 → 不播放；提供关闭开关并记忆；`canvas aria-hidden` |
| FX-25 | ECharts 6 主题与过渡 | ◐／●／● | P0 | `registerTheme('pct-dark'/'pct-light')` + `setTheme`；首次入场 700ms，更新 300ms，轮询不重播 | 背景透明；网格/轴线用令牌；色板 chart-1..6；reduce → `animation:false`；数据表/文字摘要作替代；新图表（矩阵、弦图、蜂群、断轴）用于 AI 数据质量与流转（P1 展示） |

#### 禁用清单

| ID | 项 | 处理 |
|---|---|---|
| FX-28 | 磁吸按钮、自定义光标、背景视频 | **禁止**进入任何后台工作区；磁吸仅在营销页可选且不得影响输入精度；自定义光标一律不用；背景视频不进三项目任何页面（性能与无障碍红线） |

**其他禁止项（必须）**：玻璃用于大段文字/表格/表单内容容器；滚动劫持或锁滚动；无暂停按钮的自动无限循环背景/轮播；全屏高对比频闪（>3 次/秒）；关键信息只存在于 Canvas/WebGL；为动效延迟输入反馈或伪造进度；后台常驻 three.js/GSAP 全量包/大视频；每次轮询重播数字滚动、入场 stagger 或图表入场；仅靠颜色区分状态；`will-change` 常驻滥用；`!important` 覆盖降级；用 `display:none` 隐藏可聚焦控件。

### 6.5 关键特效实现规范（规范级 CSS 参考）

以下片段为效果语义参考；落地时以 `tokens.json` 生成的 `tokens.css` 为准（附录 A 给出完整令牌片段）。其中 `.pct-aurora::before` 的四团径向渐变即 `--pct-aurora-blobs`（§4.7），而 `--pct-gradient-aurora` 为光谱线性渐变、供粒子与面积渐变取色。所有动画默认静态：氛围关键帧只放在 `@media (prefers-reduced-motion: no-preference)` 内，并叠加 `[data-pct-motion="0"]`、`[data-pct-paused="true"]` 兜底。

```css
/* 极光 Hero（FX-04）：静态渐变是最终态，漂移只是增强 */
.pct-aurora {
  position: relative;
  isolation: isolate;
  overflow: hidden;
  background: var(--pct-bg-base);
  pointer-events: none;
}
.pct-aurora::before {
  content: "";
  position: absolute;
  inset: -30%;
  background:
    radial-gradient(38% 42% at 22% 28%, rgba(79, 124, 255, .55), transparent 70%),
    radial-gradient(34% 38% at 78% 22%, rgba(139, 92, 246, .45), transparent 70%),
    radial-gradient(40% 44% at 62% 78%, rgba(34, 211, 238, .35), transparent 70%),
    radial-gradient(30% 32% at 18% 82%, rgba(244, 114, 182, .26), transparent 70%);
  filter: blur(44px) saturate(135%);
  opacity: var(--pct-aurora-opacity);
  transform: translate3d(0, 0, 0) scale(1.06);
  will-change: auto;
}
.pct-aurora::after { /* 噪点 2–4%：静态，不参与动画 */
  content: "";
  position: absolute;
  inset: 0;
  opacity: .04;
  mix-blend-mode: overlay;
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='160' height='160'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='.9' numOctaves='2'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23n)'/%3E%3C/svg%3E");
}
@media (prefers-reduced-motion: no-preference) {
  :root[data-pct-theme] .pct-aurora::before {
    animation: pct-aurora-drift var(--pct-dur-ambient) var(--pct-ease-in-out) infinite alternate;
  }
}
@keyframes pct-aurora-drift {
  from { transform: translate3d(-3%, -2%, 0) scale(1.06) rotate(0deg); }
  to   { transform: translate3d(3%, 2%, 0) scale(1.12) rotate(6deg); }
}

/* 玻璃浮层（FX-02）：强玻璃示例；常规玻璃把 bg 换成 --pct-glass-bg */
.pct-glass-strong {
  background: var(--pct-glass-bg-strong);
  -webkit-backdrop-filter: var(--pct-glass-blur);
  backdrop-filter: var(--pct-glass-blur);
  border: 1px solid var(--pct-glass-border);
  box-shadow: var(--pct-glass-shadow);
}
@supports not ((backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px))) {
  .pct-glass-strong, .pct-glass {
    background: var(--pct-glass-solid-fallback);
    -webkit-backdrop-filter: none;
    backdrop-filter: none;
    box-shadow: var(--pct-shadow-3);
  }
}
@media (prefers-reduced-transparency: reduce) {
  .pct-glass-strong, .pct-glass {
    background: var(--pct-glass-solid-fallback);
    -webkit-backdrop-filter: none;
    backdrop-filter: none;
    box-shadow: var(--pct-shadow-3);
  }
}
:root[data-pct-material="solid"] .pct-glass-strong,
:root[data-pct-material="solid"] .pct-glass,
:root[data-pct-tier="lite"] .pct-glass-strong,
:root[data-pct-tier="lite"] .pct-glass {
  background: var(--pct-glass-solid-fallback);
  -webkit-backdrop-filter: none;
  backdrop-filter: none;
  box-shadow: var(--pct-shadow-3);
}

/* 骨架 shimmer（FX-13） */
.pct-skeleton {
  border-radius: var(--pct-radius-sm);
  background:
    linear-gradient(100deg, transparent 20%, var(--pct-shimmer-shine) 50%, transparent 80%),
    var(--pct-skeleton-base);
  background-size: 220% 100%, 100% 100%;
  background-repeat: no-repeat;
}
@media (prefers-reduced-motion: no-preference) {
  :root[data-pct-theme] .pct-skeleton { animation: pct-shimmer 1.4s linear infinite; }
}
@keyframes pct-shimmer {
  from { background-position: 200% 0, 0 0; }
  to   { background-position: -200% 0, 0 0; }
}

/* 按压与焦点（FX-11）：焦点用 outline，永不清除 */
.pct-btn { transition: background-color var(--pct-dur-1) var(--pct-ease-out), border-color var(--pct-dur-1) var(--pct-ease-out), color var(--pct-dur-1) var(--pct-ease-out), transform var(--pct-dur-1) var(--pct-ease-out); }
.pct-btn:active:not(:disabled) { transform: scale(.98); }
.pct-focusable:focus-visible,
.pct-btn:focus-visible {
  outline: var(--pct-focus-width) solid var(--pct-focus-ring);
  outline-offset: var(--pct-focus-offset);
}

/* 旋转渐变描边（FX-15）：不支持 @property 时静态强调色边框 */
.pct-glow-border { border: 1px solid var(--pct-accent-fill); }
@supports (background: conic-gradient(from var(--pct-angle), red, blue)) {
  @property --pct-angle { syntax: "<angle>"; inherits: false; initial-value: 0deg; }
  @media (prefers-reduced-motion: no-preference) {
    .pct-glow-border {
      border-color: transparent;
      background: linear-gradient(var(--pct-surface), var(--pct-surface)) padding-box,
                  conic-gradient(from var(--pct-angle), var(--pct-spectrum-cyan), var(--pct-spectrum-blue), var(--pct-spectrum-violet), var(--pct-spectrum-cyan)) border-box;
      animation: pct-angle-spin 3.2s linear infinite;
    }
  }
}
@keyframes pct-angle-spin { to { --pct-angle: 360deg; } }

/* 降级总闸：L0 阻断所有氛围/装饰动画，只留 ≤100ms 的颜色反馈 */
@media (prefers-reduced-motion: reduce) {
  :root[data-pct-theme] *, :root[data-pct-theme] *::before, :root[data-pct-theme] *::after {
    animation-duration: 1ms !important;
    animation-iteration-count: 1 !important;
    transition-duration: 1ms !important;
    scroll-behavior: auto !important;
  }
}
:root[data-pct-motion="0"] *, :root[data-pct-motion="0"] *::before, :root[data-pct-motion="0"] *::after {
  animation-duration: 1ms !important;
  animation-iteration-count: 1 !important;
  transition-duration: 1ms !important;
  scroll-behavior: auto !important;
}
:root[data-pct-paused="true"] .pct-ambient,
:root[data-pct-paused="true"] .pct-ambient::before,
:root[data-pct-paused="true"] .pct-ambient::after {
  animation-play-state: paused !important;
}
```

> 说明：`animation-duration: 1ms` 的降级总闸只作用于 `.pct-*` 组件（上式为便于阅读用 `*` 表示；落地实现必须把选择器收窄为 `.pct-*`／`[data-pct-*]` 作用域，**不得**影响三项目既有组件的动效）。所有氛围动画元素必须带 `.pct-ambient` 标记，供暂停开关统一冻结。

**Spotlight（FX-09）参考**：在 `.pct-spotlight` 上监听 `pointermove`，写入 `--pct-mx`／`--pct-my`；`::after { background: radial-gradient(400px circle at var(--pct-mx) var(--pct-my), var(--pct-accent-soft), transparent 60%); opacity: 0; transition: opacity var(--pct-dur-2) var(--pct-ease-out); }`，`:hover` 时 `opacity: 1`；`@media (hover: none), (pointer: coarse), (prefers-reduced-motion: reduce)` 下不挂监听、不显示。rAF 节流坐标写入（每帧 ≤1 次）。

**数字滚动（FX-12）参考**：`countUp(el, from, to, { duration: 800, ease: 'out' })`；文本内容直接写最终值并设 `aria-label` 或相邻隐藏文本；动画期间只改 `el.textContent` 的中间帧，容器 `font-variant-numeric: tabular-nums` 且 `min-width` 预留到最大位数；`reduce`／有效档位 0 → 直接返回；同元素新值到达时取消旧 rAF，若为轮询更新则直接写值不滚动。

**粒子思考态（FX-17）参考**：`createThinkingOrb(canvas, { count: 240, diameter: 128, dpr: Math.min(devicePixelRatio, 2) })`；200–600 粒子，噪声场流动 → 向中心聚拢成核 → 呼吸；暴露 `{ pause(), resume(), destroy(), setIntensity(scale) }`；`IntersectionObserver` 与 `visibilitychange` 暂停；单帧脚本 ≤3ms（中端机），超出则自动把粒子数减半；启动条件：有效档位 ≥3、`data-pct-zone="run"`、非 `lite`、非 reduce；失败或超时（>1.5s 未就绪）回退静态光球。

### 6.6 暂停机制与降级矩阵

**暂停控件（必须）**

- 形态：可见按钮 `.pct-motion-toggle`，图标（暂停/播放）+ 文字「暂停动效」／「播放动效」，`aria-pressed="true|false"`，高度 ≥32px（触屏 40px），圆角 `--pct-radius-md`，常规按钮次级样式；不放进只有图标的溢出菜单里。
- 出现条件：当前有效档位 ≥L2，或页面存在任何自动开始且持续 >5s 的 A 层动画（含 OA 登录页极光、游戏活动 Hero、AI 运行态思考粒子）。出现位置：顶栏右侧（紧邻主题切换）、或页面控制条（Demo）、或设置面板；同一页面只放一个全局开关，局部播放/停止按钮（如 AI「停止」）独立存在。
- 行为：点击切换根属性 `data-pct-paused`；A 层动画冻结在当前帧（不回到起点），Canvas/WebGL 引擎 `pause()`；B 层必要反馈与 C 层数据更新照常；再次点击从当前帧继续；状态写入 `pct-theme.paused`。
- 系统 `prefers-reduced-motion: reduce` 生效时：A 层动画不启动（静态最终态），按钮可隐藏或显示禁用说明「已遵循系统减少动效」；**不得**用 reduce 检测替代暂停按钮——两者同时存在、各司其职。
- 局部停止：AI 运行的「停止生成」、长任务的「取消」是业务控制，与暂停开关分开，始终可见（§7.11、§7.9）。
- 验证：t4 必须在示例中演示「暂停后极光/粒子/脉冲/进度流光冻结，而按钮 hover、数字更新、图表更新、流式文本继续」。

**降级矩阵（必须实现的行为）**

| 条件 | 玻璃/材质 | 极光/渐变 | Canvas/WebGL 粒子 | 位移/缩放/旋转/抖动/tilt | 数据动效 | 暂停按钮 |
|---|---|---|---|---|---|---|
| 默认（无偏好） | 按 `data-pct-material` | 按场景强度 | 按档位与区域 | 按档位 | 按档位 | 档位 ≥L2 或存在 >5s 自动动画时显示 |
| `prefers-reduced-motion: reduce` | 不变 | 静止渐变（保留色彩） | 不启动，显示静态最终态 | 全部取消，仅 ≤100ms 颜色/透明度 | 直接跳最终值/最终图表 | 可隐藏或禁用并说明 |
| 用户点「暂停动效」 | 不变 | 冻结当前帧 | 冻结当前帧 | 照常（必要反馈） | 照常（数值继续更新） | 显示「播放动效」，`aria-pressed="true"` |
| `prefers-reduced-transparency: reduce` | 实色回退，去 `backdrop-filter` | 不变 | 不变 | 不变 | 不变 | 不变 |
| `data-pct-material="solid"` 或 `tier=lite` | 实色回退 | 不变 | `lite` 时不启动 | `lite` 上限 L1 | 不变 | 不变 |
| 不支持 `backdrop-filter` | 实色回退 + `--pct-shadow-3` | 不变 | 不变 | 不变 | 不变 | 不变 |
| 不支持 `@property`／`animation-timeline`／`scroll-state`／View Transitions | 不变 | 不变 | 不变 | 静态边框／内容默认可见／顶栏常驻／瞬时切换 | 不变 | 不变 |
| 无 WebGL／上下文丢失 | 不变 | CSS 极光海报 | 不启动/回退海报 | 不变 | 不变 | 不变 |
| `tier=lite`（低端/省电） | 实色回退 | 静态（无漂移） | 不启动 | 上限 L1 | 仅颜色/直更 | 可不显示（无持续动画） |
| 页面隐藏／离屏／窗口失焦 | 不变 | 暂停 | 暂停并停 rAF | 不变 | 继续按业务更新 | 不变 |

---

## 7. 组件视觉规范

公共组件以 `packages/shared-pc-theme` 的 `.pct-*` 类与 `tokens.css` 为唯一事实来源；三项目通过适配器（§11）把现有组件类映射到公共令牌。**视觉规范对所有项目一致，行为与语义契约也一致；差异只体现在皮肤槽位（accent/glow/spectrum）与分区档位（zone）上。**

### 7.1 组件清单与优先级

| 组件 | 类名前缀 | 优先级 | 说明 |
|---|---|---|---|
| 按钮 | `.pct-btn` | P0 | primary／secondary／ghost／danger／ai 五种变体 × sm/md/lg × loading/disabled |
| 输入与表单控件 | `.pct-input` `.pct-select` `.pct-textarea` `.pct-checkbox` `.pct-radio` `.pct-switch` | P0 | 文本域、选择、多选、开关、校验态 |
| 卡片与表面 | `.pct-card` `.pct-panel` `.pct-glass` `.pct-glass-strong` `.pct-aurora` | P0 | 常规卡、面板、常规/强玻璃、极光背景 |
| 导航 | `.pct-topbar` `.pct-sidebar` `.pct-tabs` `.pct-breadcrumb` `.pct-pagination` `.pct-bottombar` | P0 | 顶栏、侧栏、标签页、面包屑、分页、移动底栏 |
| 表格与数据展示 | `.pct-table` `.pct-kpi` `.pct-badge` `.pct-tag` `.pct-progress` `.pct-skeleton` `.pct-empty` `.pct-stat` | P0 | 发丝线表格、KPI 卡、徽标/标签、进度、骨架、空态、统计数字 |
| 浮层与反馈 | `.pct-modal` `.pct-drawer` `.pct-popover` `.pct-tooltip` `.pct-toast` `.pct-command` | P0 | 模态、抽屉、气泡、提示、消息、命令面板 |
| 状态与 AI | `.pct-status-dot` `.pct-progress-glow` `.pct-glow-border` `.pct-orb` `.pct-stream` `.pct-reveal` `.pct-rarity` | P0/P1 | 状态点、流光进度、渐变描边、思考粒子、流式文本、渐显、稀有度 |
| 主题控件 | `.pct-theme-switch` `.pct-motion-toggle` `.pct-scene-switch` | P0 | 主题切换（带 View Transition）、暂停动效、场景切换（Demo 用） |

### 7.2 按钮（FX-11）

**变体 × 皮肤**

| 变体 | 背景 | 文字 | 边框 | hover | active | 禁用 |
|---|---|---|---|---|---|---|
| primary（业务主操作） | `--pct-accent-fill` | `--pct-on-accent` | 无（1px 透明占位） | 背景 `--pct-accent-hover`；游戏/AI 可加 `box-shadow: var(--pct-glow-accent)`（L2+、非 solid 时更强） | `scale(.98)` 100ms | `--pct-text-disabled` on `--pct-surface-active`，无阴影、`cursor: not-allowed` |
| secondary | `--pct-surface` | `--pct-text-primary` | 1px `--pct-border-strong` | 背景 `--pct-surface-hover`，边框 `--pct-border-control` | 同上 | 同上 |
| ghost | 透明 | `--pct-text-secondary` | 透明 | 背景 `--pct-surface-hover`，文字 `--pct-text-primary` | 同上 | 同上 |
| danger | `--pct-danger-fill`（#DC2626，白字 4.83:1） | `#FFFFFF` | 无 | 背景 `#B91C1C`（hover 加深；暗亮一致） | 同上 | 同上 |
| ai（AI 专属生成动作） | `--pct-accent-fill` 实底（暗 `#1677FF` / 亮 `#0958D9`），或 `--pct-surface` 实底 + 渐变描边 `.pct-glow-border` | 实底方案用 `--pct-on-accent`（暗 `#0B1020` 4.61:1 / 亮 `#FFFFFF` 6.16:1）；描边方案用 `--pct-accent-ink` | 无（实底方案）；1px 渐变描边（描边方案） | 背景 `--pct-accent-hover` 或提高 `--pct-glow-strength` 并加 `--pct-glow-generative` | `scale(.98)` 100ms | `--pct-text-disabled` on `--pct-surface-active`，无阴影、`cursor: not-allowed` |

> **ai 变体为何不用渐变底承载白字**：`--pct-gradient-brand` 亮端为 `--pct-accent-fill`（暗 #1677FF / 亮 #0958D9），暗端为 `--pct-accent-2`（暗 #8B5CF6 / 亮 #6D3FE0）。实测白字对暗色端 `#8B5CF6` 仅 4.23:1、对 `#6D3FE0` 5.53:1，对亮端 `#1677FF` 4.10:1，不能全段满足 4.5:1。因此 **ai 变体禁止渐变底直接承载白字**：采用「实底 + 合规 `--pct-on-accent`」或「`--pct-surface` 实底 + `--pct-accent-ink` 文字 + 1px 渐变描边（`.pct-glow-border`，不支持 `@property` 时回退 `--pct-accent-fill` 实线）」。hover 实底用 `--pct-accent-hover`（暗 #4096FF 配 `#0B1020` 6.33:1、亮 #0747B8 配白字 8.07:1）。

**尺寸**

| 尺寸 | 高度 | 水平内边距 | 字号 | 圆角 | 图标 |
|---|---|---|---|---|---|
| sm | 28px | 10px | `--pct-fs-sm` 13px | `--pct-radius-sm` 8px | 16px |
| md（默认） | 32px（触屏 40px 用 lg） | 14px | `--pct-fs-base` 14px | `--pct-radius-md` 12px | 16px |
| lg | 40px | 18px | `--pct-fs-base` 14px | `--pct-radius-md` 12px | 20px |

**交互状态**：hover 仅改颜色/背景/光晕（100ms `--pct-ease-out`）；`:active` 加 `transform: scale(.98)` 100ms；**不放大 hover**（scale 只用于按下）。`:focus-visible` 用 `outline: var(--pct-focus-width) solid var(--pct-focus-ring); outline-offset: var(--pct-focus-offset)`，永不清除 outline 而不给替代。loading：按钮宽度不跳动（内容 opacity 0 + 16px 旋转指示器绝对居中，指示器 `animation: spin 0.8s linear infinite`，reduce 时改为静态文字「处理中…」），`aria-busy="true"` 且保持可聚焦但 `disabled` 防重复提交。禁用：`opacity` 不降（用令牌色保证可读），`aria-disabled` 或 `disabled`。仅图标按钮必须有 `aria-label`，且尺寸 ≥32×32（sm 图标按钮最小 28×28 仅限桌面密集工具条）。按钮组间距 `--pct-space-2`（8px）；主操作在表单底部右侧（移动端整宽）。危险操作需二次确认（Modal 或 Popconfirm），确认按钮用 danger 变体并写明动词（「删除项目」而非「确定」）。

> **胶囊输入框描边方案取舍**：`@property --pct-angle` 旋转渐变描边（L2+）与非旋转静态实线边框二选一；推荐前者与「旋转渐变描边」特效天然结合且文字对比度最高（暗 5.76:1 / 亮 6.16:1），不支持 `@property` 时回退静态实线。

---

### 7.3 输入与表单控件

| 控件 | 默认态 | hover | focus | 错误 | 禁用 | 只读 |
|---|---|---|---|---|---|---|
| `.pct-input` / `.pct-select` / `.pct-textarea` | 背景 `--pct-surface`，1px `--pct-border-control`，文字 `--pct-text-primary`，placeholder `--pct-text-tertiary`（≥4.5:1 已验算），圆角 `--pct-radius-md`，高 32px（textarea 最小 80px，可纵向 resize） | 边框 `--pct-text-tertiary`（hover 加深） | `outline: 2px solid var(--pct-focus-ring); outline-offset: 1px` + 边框 `--pct-focus-ring`；**不**用 `box-shadow` 单独表示焦点 | 边框 `--pct-danger-fill`，下方错误文案 `--pct-danger` + 16px 错误图标，`aria-invalid="true"` + `aria-describedby` 指向错误 id | 背景 `--pct-bg-subtle`，文字 `--pct-text-disabled`，`cursor: not-allowed` | 背景透明，边框 `--pct-border-hairline`，文字 `--pct-text-primary` |
| `.pct-checkbox` / `.pct-radio` | 16px 方/圆，1px `--pct-border-control`，未选背景 `--pct-surface` | 边框 `--pct-focus-ring` | `outline` 2px `--pct-focus-ring`，offset 2px | 边框 danger | 同上 | — |
| 选中态 | 背景 `--pct-accent-fill`，勾/点为 `--pct-on-accent`（或白，按对比度） | — | — | — | — | — |
| `.pct-switch` | 轨道 36×20px，圆角 full，关：`--pct-surface-active` + 1px `--pct-border-control`；开：`--pct-accent-fill` | 轨道亮度/边框变化 | outline 2px `--pct-focus-ring`，offset 2px | — | 同上 | — |

**表单布局**：label 在控件上方（`--pct-fs-sm` 13px，`--pct-text-secondary`，与控件间距 6px），必填用文字「（必填）」而非仅星号；辅助说明 `--pct-fs-xs` 12px `--pct-text-tertiary`；错误紧邻控件下方；字段间距 16px（`--pct-space-4`），分组间距 24px。游戏配置表单与 OA 工作区默认 `zone="calm"`：输入框聚焦描边用静态 `--pct-focus-ring`（FX-15 旋转描边仅在 L2+ 且 `zone=run/expressive`，或在 AI 生成输入区启用）。输入框 **不**默认加玻璃或发光。选择器下拉使用 `.pct-popover` 玻璃浮层。校验时机：失焦校验 + 提交校验；错误出现不抖动输入框（可用 ≤4px 一次轻抖，reduce 禁用，且非唯一信号）。

### 7.4 卡片、面板与玻璃（FX-01/02/04）

| 类型 | 类 | 背景 | 边框 | 阴影 | 圆角 | 内边距 | 用途 |
|---|---|---|---|---|---|---|---|
| 常规卡片 | `.pct-card` | `--pct-surface` | 1px `--pct-border-hairline` | `--pct-shadow-1` | `--pct-radius-lg` 16px | 20px（紧凑 16px） | 内容分组、KPI、表单区块 |
| 面板 | `.pct-panel` | `--pct-bg-elevated` | 1px `--pct-border-hairline` | 无或 `--pct-shadow-1` | `--pct-radius-lg` | 16px | 侧栏区块、设置分区 |
| 常规玻璃 | `.pct-glass` | `--pct-glass-bg` + `backdrop-filter: var(--pct-glass-blur)` | 1px `--pct-glass-border` | `--pct-glass-shadow` | `--pct-radius-lg` 16px | 按内容 | 顶栏、下拉、Popover、Tooltip、命令面板触发条（§4.6 白名单） |
| 强玻璃 | `.pct-glass-strong` | `--pct-glass-bg-strong` + 同 blur | 同上 | 同上 | `--pct-radius-xl` 20px | 24px | 命令面板、模态、抽屉、Toast、AI 助手面板（§4.6 白名单；登录表单卡禁用玻璃） |
| 极光背景 | `.pct-aurora` | 见 §6.5 | — | — | — | — | 仅登录/活动/空态 Hero，≤1 个 |

**卡片交互**：可点击卡片 hover 时背景 `--pct-surface-hover` + 边框 `--pct-border-strong`（160ms）；Spotlight（FX-09）只在 KPI 卡与快捷入口启用；3D tilt（FX-10）只在游戏活动卡与 AI 入口卡启用，且 ≤4°。卡片内标题 `--pct-fs-md` 16px/600、描述 `--pct-fs-sm` `--pct-text-secondary`、指标数字 `--pct-font-mono` 或 tabular-nums。卡片网格间距 16px（桌面）/12px（移动）。**玻璃禁区**：表格行、表单容器、长文本阅读区、设置项列表一律实底 `--pct-surface`；玻璃只做「浮在内容之上」的层，且同屏 ≤3 层。

**顶栏**：高 `--pct-topbar-h` 56px，常驻时背景 `--pct-bg-base`（或半透明 `--pct-glass-bg` 仅当已支持回退），底部 1px 发丝线；向下滚动可隐藏（FX-24，`@supports` 渐进增强，焦点进入即显现）。**侧栏**：宽 `--pct-sidebar-w` 240px（折叠 64px），背景 `--pct-bg-subtle`，右侧 1px 发丝线；激活项：背景 `--pct-accent-soft`、文字 `--pct-accent-ink`、左侧 3px 指示条（`--pct-accent-fill`）、`aria-current="page"`。**移动底栏**（仅 laiyipao 复用）：高 56px，最多 5 项，激活项同侧栏规则，安全区 `env(safe-area-inset-bottom)`。

### 7.5 标签页、面包屑、分页

- **Tabs**：下划线式。标签高 40px，文字 `--pct-text-secondary`，hover `--pct-text-primary`；激活文字 `--pct-text-primary` + 2px 底部指示条 `--pct-accent-fill`；键盘方向键切换（`role="tablist"`/`role="tab"`/`aria-selected`），焦点环围绕整个标签；内容区切换 ≤160ms 淡入（reduce 瞬时）。
- **面包屑**：`--pct-fs-sm` `--pct-text-tertiary`，分隔符 `/`（`aria-hidden`），当前页 `--pct-text-primary`，`nav aria-label="面包屑"`；最后一项不加链接。
- **分页**：按钮 32×32px（触屏 40px），当前页 `--pct-accent-soft` + `--pct-accent-ink` + `aria-current="page"`，hover `--pct-surface-hover`，禁用 `--pct-text-disabled`；页码过多用省略号并保留首尾页。

### 7.6 表格、KPI、徽标、进度、骨架、空态（FX-08/12/13/15/19）

**发丝线表格 `.pct-table`**

| 部位 | 规范 |
|---|---|
| 容器 | 背景 `--pct-surface`，1px `--pct-border-hairline`，圆角 `--pct-radius-lg`，溢出横向滚动包裹（`overflow-x: auto`，`tabindex="0"` + `role="region"` + `aria-label`） |
| 表头 | 背景 `--pct-bg-subtle`，文字 `--pct-text-secondary`，`--pct-fs-xs` 12px / 500，字距 .02em，sticky（`top: 0` 或滚动容器内） |
| 行 | 无斑马纹；行间 1px `--pct-border-hairline`；行高紧凑 36 / 默认 40 / 宽松 48px；**hover 不改行高**，仅背景 `--pct-surface-hover` |
| 单元格 | 内边距 8px 12px；数值右对齐、`font-variant-numeric: tabular-nums`；日期用等宽或 tabular；文本溢出省略号 + `title` 或详情 |
| 选中行 | 背景 `--pct-accent-soft` + 左侧 3px 内条 `--pct-accent-fill` + 勾选框已选（三重编码）；`aria-selected="true"` |
| 排序 | 表头按钮含 16px 方向图标 + `aria-sort="ascending\|descending\|none"` |
| 批量操作栏 | 选中后出现在表格上方，`--pct-glass-strong` 或 `--pct-bg-elevated` 实底 + `--pct-shadow-2`，显示「已选 N 项」+ 操作 + 清除 |
| 加载 | 首次加载显示与列数一致的结构化骨架行（`.pct-skeleton`，静态时亦可见）；刷新保留旧数据并加顶部细进度条，不闪回骨架 |
| 空态 | `.pct-empty`：图标/插图 ≤96px + 一句说明 + 主操作按钮；表格内空态行高 ≥160px |

**KPI 卡 `.pct-kpi`**：`.pct-card` 变体 + 可选 Spotlight；标题 `--pct-fs-sm` `--pct-text-secondary`；数值 `--pct-fs-2xl` 32px/600 tabular-nums（或 Geist Pixel 作微标签版本号，不用于主数值）；趋势徽标：上升/下降用箭头图标 + 文字 + 色（`--pct-success`/`--pct-danger`，但涨跌好坏不以红绿单独表达）；首次进入可数字滚动（FX-12），轮询更新不滚动。

**徽标/标签 `.pct-badge` `.pct-tag`**：高 20px（badge）/24px（tag），圆角 full（badge）或 `--pct-radius-xs` 6px（tag），内边距 2px 8px / 4px 8px，字号 12px/500。语义变体：neutral（`--pct-surface-active` + `--pct-text-secondary`）、accent（`--pct-accent-soft` + `--pct-accent-ink`）、success/warning/danger/info（对应 `--pct-text-*` 作文字 + 同色 14% 透明底；**不得**用 `--pct-fill-*` 实底配白字于小字以外的低对比组合）。稀有度徽标 `.pct-rarity`（游戏专属）：图标 + 文字 + 静态光晕（`box-shadow: var(--pct-glow-accent)`，强度随稀有度），色不是唯一编码。

**进度 `.pct-progress`**：轨道高 6px（细）/8px（默认），圆角 full，背景 `--pct-surface-active`；填充 `--pct-accent-fill`（或 `--pct-gradient-progress`），宽度通过 `transform: scaleX(var(--pct-progress))` 或 `width` 由业务驱动（宽度变化不做 transition，避免与轮询打架）；进行中可叠加流光（FX-15，L2+，非 reduce，非 L0）；`role="progressbar"` + `aria-valuenow/min/max` + 可见百分比文字；不确定进度用条纹/流光 + `aria-valuetext="处理中"`，不伪造百分比。**旋转渐变描边 `.pct-glow-border`**：仅用于 AI 运行胶囊、输入聚焦（AI/游戏）、主按钮（AI）；不支持 `@property` 或 reduce 时回退静态 `--pct-accent-fill` 边框。

**骨架 `.pct-skeleton`**：见 §6.5；形状与真实内容同高同宽（KPI 卡骨架 = 圆角 16 的卡片 + 3 条骨架线），列表骨架 3–6 行；`aria-hidden="true"`，父容器 `aria-busy="true"`；加载超过 300ms 才显示骨架（避免闪烁），超过 10s 追加文字「仍在加载…」+ 重试按钮。

**状态点 `.pct-status-dot`**：8px 圆点 + 4px 同色光晕（静态）；变体：运行中/在线（success，L2+ 脉冲 1.8–2.4s）、警告（warning）、错误（danger）、空闲（`--pct-text-tertiary`）、处理中（accent，配合旋转指示器）。**必须**与文字标签成对出现（「运行中」「在线」「已暂停」），`role="status"` 或文字可见；脉冲在 L0/L1/reduce 下静态；暂停时冻结。

### 7.7 模态、抽屉、浮层、Toast

| 组件 | 遮罩 | 面板 | 尺寸 | 动效（进入 / 退出） | 关闭与焦点 |
|---|---|---|---|---|---|
| Modal `.pct-modal` | `--pct-scrim`（点击遮罩关闭，仅非破坏性表单；破坏性确认不点外关闭） | `--pct-bg-elevated` 实底（默认）或 `.pct-glass-strong`（仅短内容确认框，且文字在面板上） | sm 480 / md 640 / lg 800 / xl 960px；圆角 `--pct-radius-xl` 20px；内边距 24px；最大高 `min(86vh, 100%)` 内部滚动 | scrim 淡入 160ms；面板 `opacity 0→1` + `translateY(8px)→0` + `scale(.98)→1`，240ms `--pct-ease-out`；退出 160ms `--pct-ease-in`；reduce 仅淡入/瞬时 | 初始焦点到首个可交互元素或对话框本身；焦点陷阱；Esc 关闭；关闭后焦点归还触发元素；`role="dialog" aria-modal="true"` + `aria-labelledby`；标题 `--pct-fs-lg` 20px/600，描述 `--pct-text-secondary`；底部按钮右对齐，主操作在右，移动端整宽 |
| Drawer `.pct-drawer` | 同 Modal | `--pct-bg-elevated` 实底，边缘 1px 发丝线 | 宽 480px（大屏可 560px），移动端 100% | 360ms 滑入（`translateX(100%)→0`，`--pct-ease-out`），退出 240ms；reduce 淡入 | 同 Modal 焦点规则；标题栏 sticky |
| Popover / Dropdown `.pct-popover` | 无遮罩 | `.pct-glass` 玻璃 + `--pct-shadow-3`，圆角 `--pct-radius-lg` 16px；菜单项 hover `--pct-surface-hover`，危险项 `--pct-danger` | 内边距 6px；菜单项高 32px（触屏 40px），圆角 8px | 160ms 淡入 + 4px 位移；退出 100ms | 锚点 `aria-expanded`/`aria-haspopup`；键盘上下/Home/End/Esc；`role="menu"`/`"menuitem"` 或 listbox；浮层内文字按强玻璃背板验算（见 §4.6），若实底背景复杂（如游戏立绘）自动回退实底 |
| Tooltip `.pct-tooltip` | 无 | 背景 `--pct-bg-elevated` 实底（反色可用 `--pct-text-primary` 底 + `--pct-bg-base` 字） | `--pct-fs-xs` 12px，圆角 8px，内边距 6px 8px，最大宽 280px | 100ms 淡入（延迟 300ms 出现）；Esc 可关 | 不承载唯一关键信息（触发元素有可访问名称）；`role="tooltip"` 关联 `aria-describedby`；触屏不依赖 hover |
| Toast `.pct-toast` | 无 | `.pct-glass` 或 `--pct-bg-elevated` 实底 + `--pct-shadow-2`；左侧状态图标（success/warning/danger/info） | 圆角 12px，内边距 12px 16px；右下角堆叠最多 3 条，间距 8px | 160ms 淡入 + `translateY(8px)→0`；退出 160ms | `role="status"`（成功/信息）或 `role="alert"`（错误）；成功 4s 自动消失、错误 8s 或手动关闭；hover/聚焦时暂停计时；有操作按钮（撤销）时 8s 且可聚焦 |

### 7.8 命令面板（FX-07，核心共享组件）

**结构（DOM 语义）**

```
<div class="pct-command-scrim">                       ← --pct-scrim；z: --pct-z-command
  <div class="pct-command pct-glass-strong" role="dialog" aria-modal="true" aria-labelledby="pct-cmd-title">
    <h2 id="pct-cmd-title" class="pct-sr-only">命令面板</h2>
    <div class="pct-command-search">                   ← 搜索图标 + input[role="combobox"]
      <input aria-expanded="true" aria-controls="pct-cmd-list" aria-activedescendant="pct-cmd-opt-N"
             aria-autocomplete="list" placeholder="搜索页面、命令或设置…" />
      <kbd class="pct-kbd">Esc</kbd>
    </div>
    <ul id="pct-cmd-list" role="listbox" aria-label="命令结果" class="pct-command-list">
      <li role="presentation" class="pct-command-group">页面</li>
      <li role="option" id="pct-cmd-opt-1" aria-selected="true" class="pct-command-item">
        <span class="pct-command-icon">…</span><span class="pct-command-label">…</span>
        <span class="pct-command-meta">⌘1</span>      ← 分组/快捷键提示
      </li>
      …
    </ul>
    <div class="pct-command-empty">没有匹配「xxx」的命令</div>
    <footer class="pct-command-footer">↑↓ 选择 · ↵ 打开 · Esc 关闭</footer>
  </div>
</div>
```

**视觉**：强玻璃面板 `--pct-radius-2xl` 28px（或 20px，与项目统一即可，公共包取 20px）、宽 `min(680px, calc(100vw - 32px))`、最大高 `min(72vh, 640px)`，水平居中、垂直位置约在视口上 1/5（`top: 15vh`，与 §5.3 一致）；搜索行高 52px，底部 1px 发丝线，输入框透明背景、无边框、`--pct-fs-md` 16px；列表最大高 = 面板高 − 104px，内部滚动，`overscroll-behavior: contain`；分组标题 `--pct-fs-xs` 12px `--pct-text-tertiary`，sticky；条目高 44px、圆角 `--pct-radius-md` 12px、内边距 8px 12px、图标 20px `--pct-text-secondary`、标签 14px、右侧 meta 12px `--pct-text-tertiary` 或 `kbd`。选中项：背景 `--pct-accent-soft` + 左侧 3px 指示条 `--pct-accent-fill`（**不**仅靠背景），`aria-selected="true"`。搜索匹配文字可用 `<mark>` 着色 `--pct-accent-ink`（背景透明，不加粗到跳行）。空态居中显示建议（「试试：模型设置、发布…」）。底部提示条高 36px，`--pct-fs-xs` `--pct-text-tertiary`，`kbd` 样式：1px `--pct-border-strong` 边框 + `--pct-radius-xs` 6px + 等宽 11px。

**动效**：打开：scrim 淡入 160ms；面板 `opacity 0→1` + `scale(.98)→1` + `translateY(-4px)→0` 200ms `--pct-ease-out`；关闭 120ms `--pct-ease-in`；**不做**全屏缩放/旋转。列表过滤结果不做逐项错峰动画（保证输入即时）。`reduce`：仅淡入或瞬时。L0 亦可用（无动效）。

**交互契约（与项目实现对齐，公共包只提供视觉/行为参考实现）**

| 项 | 要求 |
|---|---|
| 全局唤起 | `Ctrl+K` / `⌘K` 切换；`/` 仅在非输入元素聚焦时可作可选快捷键；`Ctrl+/` 或 `?` 打开快捷键帮助（可选） |
| 输入防抖 | 60–80ms；≤500 条时同步过滤可接受；>50 条结果虚拟滚动（或分组分页显示） |
| 键盘 | ↑↓ 移动（循环或到头停止，与项目现有实现一致即可，但需在 footer 提示）、Home/End、Enter 打开、Esc 关闭、Tab 在面板内循环或切到结果区（不得逃逸到背景） |
| 焦点 | 打开时保存触发元素；焦点移入输入框；关闭后归还触发元素（若已不存在则到 `main` 或 body）；背景内容 `inert` 或 `aria-hidden`（避免双 Tab 顺序） |
| 滚动锁定 | 打开时锁 body 滚动（`overflow: hidden` + 补偿滚动条宽度）；关闭恢复 |
| 状态持久 | 最近使用的命令（最多 5 条）可选；不持久搜索词 |
| 无障碍 | `role="dialog" aria-modal="true"` + `aria-labelledby`；输入 `role="combobox" aria-expanded="true" aria-controls aria-activedescendant`；列表 `role="listbox"`；条目 `role="option"`；结果数量变化通过 `aria-live="polite"` 播报「N 个结果」（视觉隐藏） |
| 性能 | 打开到可输入 ≤100ms；过滤到渲染 ≤50ms（500 条内）；不使用 `backdrop-filter` 动画；列表项无独立 `backdrop-filter` |
| 适配 | OA：替换 AppShell.vue 现有 `.command-palette` 外观（保留现有 `⌘`/`Ctrl+K`、`data-oa-command-search`、分组与焦点管理逻辑）；laiyipao：`AdminLayout.vue:450` 现有命令面板换肤；augmentor：新建（P1） |

### 7.9 游戏后台专属规范（laiyipao，默认 L2，`scene=game`）

- **视觉基调**：暖中性底（`#15171C` 墨岩 / `#F4F1EC` 暖白）+ 火焰橙 `#FF6B35` 主强调 + 深紫 `#8B5CF6` 与暖金 `#FFD33D` 点缀；玻璃与极光只出现在活动 Hero 与顶部活动横幅，后台工作区（表格、配置、日志）为实底卡 + 发丝线。
- **稀有度光晕（FX-19）**：`.pct-rarity` 以「图标形状 + 文字标签 + 光晕强度」编码，建议映射：普通 N（无光晕、`--pct-text-tertiary`）、稀有 R（`--pct-accent-fill` 静态光晕 8px）、史诗 SR（`--pct-spectrum-violet` 静态光晕 16px）、传说 SSR（`--pct-spectrum-amber` 光晕 24px + hover 时 `--pct-glow-strength` 增强）。暗底上 `#8B5CF6` 对 surface 仅 4.06:1，**仅可作光晕/描边等图形用途**，稀有度文字用 `#A78BFA`（6.32:1）；`#FFD33D` 对 surface 12.0:1 可作文字。禁止彩虹循环流光与频闪。
- **Confetti／光爆（FX-18）**：触发点仅限「发布成功」「版本达成」「活动上线」等单次里程碑（`zone="expressive"`，L2+ 可到 L3）；Canvas 2D 或 DOM 粒子，600–1200ms 单次爆发，取当前皮肤光谱色（火焰橙/暖金/紫/青），粒子数 ≤120（桌面）／≤60（移动），不遮挡按钮、不锁滚动、不覆盖输入；`reduce`、L0、暂停状态不播放；提供「减少庆祝动效」偏好并持久化（`pct-theme.reducedCelebration=true`）。
- **活动 Hero（FX-04/05）**：游戏首页/活动页顶部可用极光 Hero 或 WebGL 丝带（仅 L3 且非 lite）；后台列表页不使用。Hero 上标题可用 Geist Serif（中文回退宋体）或 Geist Pixel 微标签展示版本号/赛季号；正文仍用 `--pct-font-sans`。
- **配置表单（`zone="calm"`）**：数值输入、开关、下拉、奖励表等一律 `zone="calm"`（上限 L1）：无粒子、无 tilt、无流动描边；仅保留按压缩放与颜色反馈。奖励表/概率表用发丝线表格 + 等宽数字；危险操作（删除道具、清空奖励）使用 danger 按钮 + 确认 Modal，按钮文案写明「删除道具」。
- **发布/达成流程**：发布进度用 `.pct-progress-glow`（L2 起，非 reduce），阶段文字「校验配置 → 上传资源 → 提交审核 → 完成」逐项标注状态图标 + 文字；完成后可播一次光爆/Confetti（若允许），并在结果卡展示 Geist Pixel 的版本号与时间。
- **移动端**：laiyipao 已有移动底栏与玻璃顶栏；底栏保持实底 `--pct-bg-elevated` + 顶部发丝线，不用玻璃（性能与可读性）；玻璃仅用于顶栏滚动后状态与浮层。触控目标 ≥40px（按钮 lg / 列表项 44px）。
- **ECharts**：游戏数据（留存、流水、在线）用 `pct-dark`/`pct-light` 主题，色板按 §4.3 顺序；图表容器高度 ≥240px，带文字摘要（如「近 7 日流水 12.4 万，环比 +8%」）。

### 7.10 AI 专属规范（augmentor，默认 L1，运行态局部 L3，`scene=ai`）

- **视觉基调**：中性暗底（`#0A0D14` / `#161B27`）+ 电光蓝 `#1677FF` 主强调 + 紫罗兰 `#8B5CF6` 次强调 + 青 `#22D3EE` 光谱点缀；AI 生成中局部使用蓝→紫→青光谱渐变（仅作为图形：进度、描边、粒子、图表线），文字对比度按 §4.4。
- **输入区（AI 胶囊输入框）**：`--pct-radius-2xl` 28px 或胶囊 full，背景 `--pct-surface`，1px `--pct-border-control`；聚焦时 `zone=run`/L2+ 可显示 `.pct-glow-border` 旋转渐变描边（2px，蓝→紫→青，3.2s linear，reduce/不支持时静态 `--pct-focus-ring` outline 仍必须存在）；发送按钮用 ai 变体（见 §7.2 注：实底/描边方案）；输入区可附加提示「Enter 发送 · Shift+Enter 换行」。
- **思考粒子簇（FX-17）**：运行态显示 `.pct-orb`（128px，粒子 240 个，Canvas 2D），位置在对话流中的助手消息占位内或输入区上方；下方必须同时显示阶段文字与进度（如「正在分析数据质量… 第 2/5 步」）+「停止生成」按钮；完成后粒子淡出（160ms）替换为回答文本；`reduce`/L0/暂停/低端时显示静态光球（径向渐变圆 + 静态内环）；`aria-hidden="true"`，状态经 `role="status" aria-live="polite"` 文本节点播报阶段变化（不是逐 token）。
- **流式文本（FX-16）**：回答逐块追加（不是逐字抖动）；生成中在末尾显示 2px×1em 呼吸光标（1s 周期，reduce 静态块）；段落容器预留最小高度或底部锚定防跳动；提供「停止生成」始终可见；停止后保留已生成内容并显示徽标「已停止」；生成失败显示错误卡 + 「重试」；长回答可折叠「思考过程」（默认折叠，摘要一行）。
- **运行胶囊/状态**：`.pct-glow-border` 胶囊 + 状态点（处理中：accent 旋转指示器；已完成：success 静态点；已停止：neutral）；阶段进度用 `.pct-progress-glow`（真实步骤驱动，不伪造百分比，不确定时显示流光条纹 + 阶段文字）。
- **模型/数据集 KPI**：数值用 `--pct-font-mono` 或 tabular-nums + 可选数字滚动（首次）；Token 计数、版本号、延迟可用 Geist Pixel 微标签；趋势色与箭头双编码。
- **数据质量与数据流图表（ECharts 6）**：矩阵图（字段 × 质量维度：完整率/唯一性/一致性/有效性）、弦图/桑基图（数据源 → 清洗 → 训练集流向）、蜂群图（样本分布）、断轴图（极端值）；统一 `pct-dark`/`pct-light` 主题，背景透明，网格线 `--pct-border-hairline`，轴标签 `--pct-text-tertiary`（≥4.5:1 于 surface）；每张图必须配「文字摘要 + 数据表切换」（`<details>` 或 Tab），屏幕阅读器可读；`reduce` 时 `animation:false`；首次入场 700ms 错峰 ≤320ms，更新 300ms，轮询刷新不重播。
- **设置/配置区**：`zone="calm"`，无粒子、无发光描边动画、无 tilt；仅颜色与按压反馈。
- **登录/欢迎页**：可用极光 Hero（暗色，aurora-opacity .45）或 L3 WebGL 丝带（可选），标题用 Geist Serif；表单卡片用 `.pct-glass-strong`（在极光上按最坏背板验算，或直接用实底 `--pct-surface` + `--pct-shadow-3` 最稳妥）。
- **无障碍与降级**：所有生成状态变化有文字状态（`aria-live` 只播报阶段级变化，如「开始分析」「第 2 步，共 5 步」「已完成」）；粒子 Canvas 不承载信息；`prefers-reduced-motion` 下无粒子/无光标闪烁/无流光，仍有阶段文字与静态进度。

### 7.11 AI 运行态全流程规范（`data-pct-zone="run"`）

1. **进入运行态**：用户发送或任务开始 → 容器加 `data-pct-zone="run"`；显示占位消息（粒子簇或静态光球）+ 阶段文字 + 停止按钮；若 `reduce`/L0/lite → 静态光球 + 文本；若有效档位 <L3 → 不启动粒子，显示静态光球/旋转指示器。
2. **进行中**：阶段进度更新（真实步骤）；流式文本追加 + 呼吸光标；不重播入场动画；不阻塞滚动（用户可自由滚动，但若用户未手动上滚则自动跟随底部，使用 `scroll-behavior: auto` 或极短平滑，reduce 时自动）。
3. **完成**：粒子淡出 → 回答卡（实底 `--pct-surface`）替换占位；光标消失；状态徽标「已完成」；可选轻量 glow + 勾号（AI 默认不播 Confetti；若 `reducedCelebration=false` 且用户选择「庆祝动效」，可播放 ≤900ms 的小范围光爆，仅限结果卡内）；移除 `data-pct-zone="run"`（或保留但粒子停止）。
4. **停止/失败**：点击「停止生成」→ 立即停止流（≤100ms 反馈）、保留已生成内容、光标变静态、状态「已停止」、移除运行态；失败 → 错误卡（danger 色 + 图标 + 文案 + 「重试」按钮），保持可访问焦点到错误摘要。
5. **暂停动效开关开启时**：粒子冻结当前帧、光标不闪、流光停止；流式文本与阶段文字照常更新；完成时粒子直接移除（不播淡出）；用户仍可停止。
6. **离屏/切后台**：粒子暂停 rAF，回到前台继续；流式接收在后台继续（业务层），回到前台一次性渲染最新文本。

### 7.12 OA 专属规范（oa4rust，默认 L1，`scene=oa`）

- **视觉基调**：冷调墨蓝暗底（`#0A0D14` / `#161B27`）+ 靛蓝 `#818CF8`（暗）/ `#4F46E5`（亮）主强调 + 青 `#22D3EE` 点缀；极光仅登录页与空态（aurora-opacity .22 暗 / .16 亮，L1 静态，登录页可一次性 L2 漂移）；工作区零持续动画。
- **登录页**：全屏极光 Hero（暗色默认；亮色为淡色静态渐变）+ 居中实底登录卡（`--pct-surface` + `--pct-shadow-3`，宽 ≤420px，内边距 32px，`--pct-radius-2xl` 28px；登录表单卡禁用玻璃，见 §4.6）；标题 Geist Serif 32–40px，副标题 `--pct-text-secondary`；输入框与主按钮按 §7.3/§7.2；登录按钮 loading 态不跳动；错误提示在表单顶部 `role="alert"`；登录成功可用一次视图过渡进入工作区（FX-20，reduce 瞬时）。登录卡用实底保证任意极光强度下文字对比度达标（§4.6）。
- **工作区外壳**：顶栏 56px（左：Logo/工作区名；中：命令面板触发器；右：主题切换、暂停动效、头像菜单）；侧栏 240px 可折叠 64px（激活项左侧 3px 指示条 + `--pct-accent-soft` 背景 + `aria-current="page"`）；内容区最大宽 1600px，页边距 24px（紧凑 16px）；面包屑在标题上方；页面标题 `--pct-fs-xl` 24px/600。
- **KPI 与数据**：OA 的 KPI 卡默认实底 + 发丝线 + 可选 Spotlight（L1 精确指针 hover 即可，因 Spotlight 是 B 层）；首次进入数字滚动一次（L1 允许），轮询/刷新不滚动；趋势箭头 + 文字 + 色。
- **表格**：按 §7.6；OA 表格密集，默认行高 40px，紧凑 36px；数值/日期列等宽 tabular-nums；批量操作栏出现时用实底 `--pct-bg-elevated`（不用玻璃，避免压住表格文字造成对比度下降）；表格容器不做玻璃。
- **命令面板**：替换 `AppShell.vue` 现有 `.command-palette` 视觉，保留现有快捷键（`⌘`/`Ctrl+K`）、`data-oa-command-search`、分组（页面/操作/设置）与焦点管理逻辑；强玻璃面板（暗 .86 / 亮 .92）保证列表项文字 ≥4.5:1（实测暗 14.96/8.93/5.49，亮 15.14/6.77/4.63）；条目选中态用 `--pct-accent-soft` + 3px 指示条；OA 不使用液态折射（FX-03 为 ○）与 tilt（FX-10 为 ○）。
- **表单与设置（模型设置、网关配置等）**：`zone="calm"`；仅颜色/按压/焦点环反馈；危险操作（删除网关、清空记录）danger 按钮 + 确认 Modal；保存反馈用 Toast（成功 4s）或行内状态。
- **长任务（导入/导出/批处理）**：`.pct-progress-glow` + 阶段文字 + 取消按钮；完成后 Toast + 可选轻量勾号（不播 Confetti）。
- **亮色主题**：OA 亮色为暖中性白 `#F5F4F1`，强调 `#4F46E5`（白字 6.29:1，hover `#4338CA` 白字 7.90:1），焦点环 `#2F5FE8`（对白 5.35:1）；玻璃亮色常规 .78 仅在浅色背景上使用，强玻璃 .92 用于命令面板/模态。

### 7.13 主题切换、场景切换与视图过渡（FX-20）

- **控件形态**：`.pct-theme-switch` 为分段式或图标按钮组（亮色/暗色/跟随系统），高 32px，位于顶栏右侧；`role="radiogroup"` 或按钮组 + `aria-pressed`；当前项 `--pct-accent-soft` 背景 + `--pct-accent-ink` 文字 + 图标（太阳/月亮/显示器）+ 可选文字标签（窄屏只留图标 + `aria-label`）。切换后立即生效（≤100ms），状态写入 `pct-theme.theme`（`light|dark|system`）。
- **切换动效**：`document.startViewTransition(() => applyTheme(next))`，`::view-transition-new(root)` 以切换按钮中心为原点做 `clip-path: circle(0 at x y)` → `circle(150% at x y)` 扩散，260–360ms `--pct-ease-out`；`::view-transition-old(root)` 不额外动画（`animation: none`）；仅当 `@supports (view-transition-name: none)` 且非 reduce 且有效档位 ≥L2（OA 为 L1 时可用更短纯淡入 160ms，或直接用瞬时）时启用；不支持的浏览器瞬时切换；不阻塞点击。**不**做全屏缩放/旋转/翻转。
- **避免闪烁**：在 `<head>` 最前内联同步脚本读取 `localStorage["pct-theme"]` 并在 `<html>` 上设置 `data-pct-*` 属性，先于首屏绘制；无存储时用 `prefers-color-scheme` 与场景默认；`<meta name="theme-color">` 按主题切换为 `--pct-bg-base`。
- **场景切换（仅 Demo）**：`.pct-scene-switch` 三选一（OA／游戏后台／AI），切换 `data-pct-scene`、默认档位与 `data-pct-zone`；Demo 中用户已手动调整的档位不被场景切换覆盖（或切换时重置为场景默认并提示），规则需在 Demo 说明中写明。
- **主题令牌作用域**：所有令牌挂在 `:root[data-pct-theme="dark"|"light"]`，不依赖 `prefers-color-scheme` 媒体查询来切色（由脚本把 system 解析为具体值）；避免 FOUC 与「系统亮色 + 用户选暗色」冲突。

### 7.14 图标、插图与空态

- **图标**：线性图标，24×24 viewBox，`stroke-width: 1.8`，圆角端点/连接（与 OA 现有 `.command-item .icon` 一致）；尺寸 16/20/24；颜色继承 `currentColor`，默认 `--pct-text-secondary`，激活 `--pct-text-primary` 或 `--pct-accent-ink`；装饰性图标 `aria-hidden="true"`，独立图标按钮必须有 `aria-label`；不引入新图标库，三项目沿用现有图标集（OA 内联 SVG、laiyipao Element Plus 图标、augmentor lucide/antd 图标按现有依赖），公共包只提供样式钩子 `.pct-icon`。
- **插画/空态**：空态用轻量内联 SVG 或 CSS 渐变几何体（≤96px），暗亮各一套或使用 `currentColor` + 令牌；不引入大体积 3D 插图资源；空态文案一句说明 + 主操作；错误页（404/500）可用极光背景 + Geist Serif 大标题 + 返回按钮。
- **Logo/品牌**：三项目各自保留 Logo；公共包不内置品牌资产；Demo 用文字标识 + 场景色区分。

### 7.15 文案与状态表达

- 所有状态必须「文字 + 图标/形状 + 颜色」至少两重编码；纯图标状态（如仅一个红点）不合格。
- 按钮文案用动词（「保存设置」「开始生成」「发布版本」）；加载中按钮保持原宽度并显示「处理中…」或加载指示 + 原文案，避免「确定」这类模糊文案。
- 时间/数字：数字用 tabular-nums；相对时间（「3 分钟前」）附 `title` 绝对时间；大数用千分位；单位与数值间不换行。
- 空态/错误/加载/成功/禁用/只读六态在公共组件 CSS 中都有对应类或属性选择器，示例必须演示。

---

## 8. 现有设计资产延续与升级点

原则：**保留三项目已验证的布局结构、信息架构与交互逻辑，只统一视觉令牌与效果分层；不推倒重写，不制造双套并行样式。** §0 第 9 条与 §8.2–§8.4 中的文件与行号作为核对锚点，具体接入以 §11 适配器契约为准。

### 8.1 反向别名映射（只加层、不改值）

**方向固定**：公共层定义 `--pct-*`（§3），三项目适配器只做 `--pct-x: var(--现有变量)` 的**反向别名**，把现有语义接入公共层；**绝不重定义** `--lyp-*`／`--el-*`／`--canvas`／`--brand`／`--color-*`／`--ai-*`、`--bg-base`／`--text-primary` 等任何既有变量，也不改业务组件内部 `var(--...)` 调用点（§3.5）。

| 项目 | 公共令牌（左） | 反向别名指向的现有变量（右） | 说明 |
|---|---|---|---|
| oa4rust | `--pct-accent-fill` / `--pct-accent-ink` | `var(--accent-fill)` / `var(--accent)` | 随 `[data-theme]` 与 `data-pct-scene="oa"` 切换；公共组件另用 §3.3 合规派生槽 |
| oa4rust | `--pct-bg-base` / `--pct-surface` / `--pct-bg-elevated` | `var(--bg-base)` / `var(--surface)` / `var(--bg-elevated)` | 中性底与表面 |
| oa4rust | `--pct-text-primary` / `--pct-text-secondary` | `var(--text-primary)` / `var(--text-secondary)` | 文字层级 |
| oa4rust | `--pct-glass-bg` / `--pct-glass-blur` | `var(--bg-glass)` / `var(--glass-blur)`（`o2-design.css:78-81, 227-229`） | 公共浮层在适配器作用域内按 §4.6 升档；既有 `.glass-card` 原值保留 |
| oa4rust | `--pct-dur-fast` / `--pct-dur-normal` | `var(--duration-fast)` / `var(--duration-normal)`（150/250ms，`:140-141`） | 公共层沿用项目既有节奏，§6.3 为新特效另设 `--pct-dur-*`，不改既有过渡 |
| laiyipao | `--pct-accent-fill`（GAME 暗） | `var(--lyp-accent)`（`tokens.css:32`，`#ff6b35`）；`--el-fire`（`:41`）保持不动 | 受 `designTokens.contract` 保护；公共按钮另按 `--pct-on-accent` 取深色字保证对比度 |
| laiyipao | `--pct-glass-bg`（GAME 暗） | `var(--lyp-glass-bg)`（`tokens.css:65`，`rgba(20,26,33,.82)`） | `--lyp-glass-*`、`--lyp-motion-*` 同名同值不动；公共浮层另按 §4.6 取档 |
| laiyipao | `--pct-radius-md` / `--pct-dur-fast` | `var(--lyp-radius)`（10px，`:72`）／`var(--lyp-motion-fast)`（120ms，`:95`） | 公共组件沿用或按 §5.2/§6.3 取 `--pct-*` 值，不改业务组件内部尺寸 |
| augmentor | `--pct-accent-fill` / `--pct-accent-ink` | `var(--color-primary)`（由 `adapters/augmentor/theme.ts` 从 antd `ConfigProvider theme.token` 同步） | 不替换 antd 组件库；`pct-dark`/`pct-light` 图表色板在适配器内注册 |

> **禁止**：在适配器里写 `--lyp-accent: var(--pct-accent-fill)` 或把 `--el-fire` 指向公共令牌——这会改变既有变量的值与求值链，触发 `designTokens.contract` 失败。未列出的现有变量按 §3.4 语义就近接入；适配器以注释写明映射关系，禁止在业务组件里直接写死十六进制颜色。
> **既有对比度缺口**：laiyipao 暗底橙按钮白字 2.84:1、augmentor 亮色 AntD 蓝 4.10:1 属既有基线，首期**不改既有组件**；公共 `.pct-*` 组件用 §3.3 合规槽位，是否同步修复既有组件列 §13 Q4 待用户决策。

### 8.2 oa4rust 延续与升级点

**保留**

- 布局骨架与命令面板交互逻辑：`frontend/apps/desktop/src/layouts/AppShell.vue` 的 `.command-palette-trigger`（:93）、`.command-palette.ai-panel[role="dialog"]`（:183-188）、`.command-palette-header` 的 `⌘`/「快速导航」/「↑↓ 选择 · Enter 打开 · Esc 关闭」、`.command-palette-list[role="listbox"]`、`.command-item` 图标/标签/分组结构、焦点管理（:402-406）、`data-oa-command-search`、局部 `--shell-brand/--shell-soft/--shell-hairline`（:505-507）；`main.ts:13` `import './styles/o2-design.css'` 入口。
- 既有工程习惯：`o2-design.css` 的 `--ai-grid-unit: 8px`（:242）、`--ai-grid-8: 64px`（:249）、`.skip-link`（:392-393）、`.glass-card`（:391）、`.skeleton` 与 `@keyframes shimmer`（:389-390）、`@keyframes ai-shimmer`（:400）、`[data-theme="dark"]`（:186）、`:focus-visible`（:441）与 `@media (prefers-reduced-motion: reduce)`（:433）。

**升级**

| 项 | 现状 | 升级为 | 原因 |
|---|---|---|---|
| 玻璃透明度 | 暗 `--bg-glass: rgba(13,21,37,.65)`（:227）、亮 `rgb(255 255 255 / 80%)`（:78） | 既有 `.glass-card` 原值不动；**新增公共浮层**用暗常规 `.68` / 强 `.86`，亮常规 `.78` / 强 `.92`，模糊 `blur(18px) saturate(160%)`；`@supports` 与 `prefers-reduced-transparency` 实色回退 | 实测最坏背板下亮色 .80 无法保证 tertiary 4.5:1；命令面板/模态需要强玻璃 |
| 玻璃用途 | `.glass-card`（:391）用于卡片 | 既有卡片保留；**新增公共组件**卡片改实底 `.pct-card`，玻璃仅浮层白名单 | 大段文字/表格/表单不压在可变背板上 |
| 骨架 shimmer | `.skeleton` 与 `@keyframes ai-shimmer`（:389-400） | 统一 `--pct-skeleton-base` + `--pct-gradient-shimmer` 1.4s 低对比；`aria-busy` 与 reduce 静态 | 降低亮度对比、统一无障碍语义 |
| 场景皮肤 | 局部 `--shell-brand` 等 | OA 皮肤槽位（靛蓝 `#818CF8` / `#4F46E5`） | 三项目统一语义、OA 身份保留 |
| 暂停开关 | 无 | 顶栏新增 `.pct-motion-toggle`（登录页极光或任何 >5s 自动动画存在时显示） | §6.6 必需 |
| 主题切换 | 已有暗切换（`main.ts:16` `document.body.dataset.theme`） | 统一 `data-pct-theme` + 三态（亮/暗/跟随系统）+ 圆形扩散过渡 | 跨项目一致、防 FOUC |

### 8.3 laiyipao 延续与升级点

**保留**

- `admin/src/styles/main.css` 的 `.glass-surface`（:485-495，`@supports` 回退）、`.skeleton-row/.skeleton-bar`（:498-511）、`lyp-page-in` 240ms（:521-526）、`:focus-visible`（:465）、`prefers-reduced-motion`（:385,471）、`.page > .page-skeleton ~ *`（:535）等既有结构；`tokens.css` 的现有变量名与 `--lyp-ai-accent: #c9a7ff`（:86）的身份；`AdminLayout.vue:450` 的命令面板入口与移动底栏；`login/index.vue:484-486` 的两栏登录布局。
- 游戏后台的暖色调身份与火焰橙主色（暗色）。

**升级**

| 项 | 现状 | 升级为 | 原因 |
|---|---|---|---|
| 火焰橙主按钮 | `--lyp-accent: #ff6b35` 白字：实测 **2.84:1** | 既有按钮首期不动；**公共 `.pct-btn-primary`** 在 GAME 暗皮肤保留 `#FF6B35` 底但文字用 `--pct-on-accent` `#1A0E07`（6.67:1），亮色皮肤用 `#C2410C` 配白字（5.18:1） | 既有基线缺口列 §13 Q4 待用户决策；公共组件先满足 WCAG AA，不以「品牌色不能改」为由留不合规 |
| 页面入场 | `.page-in` 240ms 淡入 + 8px 位移 | 统一 `--pct-dur-3` 240ms + 4–8px 位移；`zone=calm` 工作区关闭错峰；reduce 瞬时 | 与公共动效预算一致 |
| 骨架 shimmer | `lyp-skeleton-shimmer` 1.2s | 统一 1.4s 低对比；reduce/暂停静态 | 降低刺激 |
| 玻璃 | `.glass-surface` 单一档 | 既有 `.glass-surface` 不动；**新增公共浮层**用常规/强两档 + 实色回退 + §4.6 白名单（顶栏、浮层；登录卡实底） | 防玻璃覆盖表格/表单 |
| 背景特效 | 暂无统一暗亮主题与动效档位 | 接入 `data-pct-theme/scene=game/motion/material/paused/zone`；活动 Hero 可用极光，后台 `zone=calm` 实底 | 支持 §6.3 分区与暂停 |
| 庆祝动效 | 无 | 发布/达成时单次光爆/Confetti（FX-18，`zone=expressive`），可关 | 游戏身份的高光时刻，严格限定触发条件 |

### 8.4 augmentor 延续与升级点

**保留**

- `web/src/main.tsx:5,18,20` 的 antd `ConfigProvider` + `zhCN` 结构；`web/src/components/QualityChart.tsx` 的数据可视化组件结构；AI 对话/数据质量/数据流三大业务视图（以现有源码为准）；不引入新 UI 框架。
- 电光蓝 `#1677FF` 在暗色实底按钮上的身份（配深色文字 `#0B1020`，4.61:1）。

**升级**

| 项 | 现状 | 升级为 | 原因 |
|---|---|---|---|
| 图表硬编码 | `QualityChart.tsx:48` `itemStyle: { color: '#1677ff' }` | 新增图表统一走 `pct-dark`/`pct-light` ECharts 主题与色板随主题切换；`animation:false` on reduce；配文字摘要/数据表；既有硬编码首期不动，列 §13 Q4 | 暗亮一致、无障碍 |
| antd 主题 | 默认 antd 主题（`ConfigProvider` 未注入 token） | `adapters/augmentor/theme.ts` 读取 `ConfigProvider theme.token` 同步到公共令牌；公共组件与 antd 同色，不替换 antd 组件库 | 表单/表格/弹窗与公共组件同色 |
| 亮色强调 | 沿用 `#1677FF` 作主按钮/文字：白字 4.10:1、蓝字 on 白 4.10:1 | 既有 AntD 组件首期不动；**公共 `.pct-*` 组件**亮色 AI 皮肤主按钮用 `#0958D9`（白字 6.16:1），hover `#0747B8`（8.07:1）；青 `#0891B2`、紫 `#6D3FE0` 作图表/次强调 | 既有基线缺口列 §13 Q4 待用户决策；公共组件先满足 WCAG AA |
| 运行态 | 未见统一粒子与流式规范 | §7.10/§7.11 的思考粒子簇、流式文本、阶段进度、停止按钮、暂停开关 | 强化 AI 身份表达与无障碍 |
| 图表升级 | 基础图表 | 追加矩阵/弦图/蜂群/断轴等（P1 展示），统一主题与 300ms 更新过渡 | 2026 数据表达，不重播入场 |

### 8.5 冲突清单与取舍（不折中）

| 冲突 | 两端 | 裁决与理由 |
|---|---|---|
| laiyipao 品牌橙 `#FF6B35` + 白字 = 2.84:1 | 品牌视觉 vs WCAG AA 4.5:1 | **公共组件无障碍优先、既有组件待决**：公共 `.pct-btn-primary` 暗色用深色字 `#1A0E07`（6.67:1）保留橙底，亮色用 `#C2410C` 配白字；既有 `--lyp-accent` 按钮首期不改，是否同步修复列 §13 Q4 |
| antd 默认蓝 `#1677FF` + 白字/白底 = 4.10:1 | 框架默认 vs WCAG AA | **公共组件无障碍优先、既有组件待决**：公共 `.pct-*` 亮色用 `#0958D9`（6.16:1）、暗色实底按钮配深色字 `#0B1020`（4.61:1）；既有 AntD 组件首期不改，列 §13 Q4 |
| oa4rust 亮色玻璃 `rgba(255,255,255,.80)` + tertiary | 既有玻璃 vs 文字对比度 | **强玻璃 + 白名单**：既有 `.glass-card` 不动；新增公共浮层常规 `.78` 仅浅底浮层，承载 tertiary 的面板用 `.92`（4.63:1）或实底 |
| 玻璃拟态 vs 高密度表格/表单 | 2026 潮流 vs 长时可读性与性能 | **分层裁决**：玻璃仅浮层与 Hero 卡；表格/表单/长文一律实底 + 发丝线（§4.6、§7.4） |
| 高特效 vs 暂停/减少动效 | 视觉表现 vs 前庭安全与低端设备 | **双保险**：系统 `prefers-reduced-motion` 强制 L0 + 可见「暂停动效」按钮（§6.6）；数据更新与必要反馈永不冻结 |
| 三项目既有动画时长（150/250ms、120ms、240ms） | 各自习惯 vs 公共节奏 | **公共组件统一 §6.3**，项目既有非公共组件过渡保持原值，不强行改业务代码 |
| 暗亮主题切换机制（`data-theme` vs antd token） | 现有实现各异 vs 统一 `data-pct-*` | **根属性为唯一事实来源**，适配器同步项目既有属性与 antd token；不修改三项目业务组件内部状态逻辑 |

---

## 9. 性能与运行流畅预算

指标面向 2026 主流 PC（1080p，Chrome/Edge，中端 CPU/GPU），移动触屏按更严一档执行；**体积类上限已按用户决策 m00833 取消，只记录实测体积，不再因体积判失败**；运行流畅阈值仍是验收门槛。t4 示例与后续三项目接入均按本节验证。

### 9.1 首屏与运行时预算

| 场景 | 指标 | 预算 | 测量方式 |
|---|---|---|---|
| 首屏 | 公共主题 CSS（`tokens.css` + `effects.css` + 适配器）传输体积（gzip） | **仅记录实测，无上限**（m00833 取消体积预算；可选 `particles.js` 仅在需要时动态 import） | `pnpm build` 产物统计（只读报告） |
| 首屏 | 主题内联脚本（防 FOUC）执行 | ≤2ms，同步于 `<head>` | Performance 面板 |
| 首屏 | 首帧到可交互（FCP/TTI 增量，相对 unretheme 基线） | INP p75 ≤150ms（良好阈值 ≤200ms）；FCP 不回退；主题示例 LCP ≤1.5s（本地） | Lighthouse / Performance 面板 |
| 首屏 | 首屏布局偏移（CLS，由主题引入） | ≤0.05（审计契约上限），严控目标 ≤0.02；字体/插图不造成跳动 | Lighthouse / CLS 记录 |
| 运行时 | 持续动画主线程脚本时间 | 0ms/帧（纯 CSS 动画）；Canvas 单帧脚本 ≤3ms（中端机） | Performance 录制 10s |
| 运行时 | 桌面 idle 帧率（无运行态粒子） | ≥58fps（60Hz）；长任务 ≤50ms；掉帧 >5% 的连续段 ≤1s | Performance 录制 10s |
| 运行时 | AI 运行态粒子开启时帧率 | ≥50fps（中端机）；低端自动 `lite` 不启动粒子 | Performance 录制 10s |
| 运行时 | 连续动画期间 CPU 占用增量（Chromium 任务管理器，单标签页） | ≤8%（纯 CSS 极光/脉冲）；≤15%（含 Canvas 粒子） | 任务管理器采样 30s |
| 运行时 | GPU 显存/纹理增量（WebGL 丝带开启时） | ≤32 MB；`webglcontextlost` 与页面卸载必须释放上下文 | Chrome 任务管理器 / WebGL 检查 |
| 交互 | 命令面板打开到可输入 | ≤100ms | 性能标记 `performance.mark` |
| 交互 | 命令面板过滤 500 条到渲染 | ≤50ms（输入防抖 60–80ms 不计入） | 性能标记 |
| 交互 | 主题切换（含 View Transition） | ≤360ms 完成，不阻塞输入 | 性能标记 |
| 交互 | 按钮 hover/press 反馈延迟 | ≤100ms（实际由 CSS 过渡决定） | 视觉检查 |
| 网络 | 字体下载 | **0 KB**（Geist 系列为本地/回退声明，不外链 CDN） | Network 面板 |

### 9.2 并发与合成层预算

| 项 | 上限 | 说明 |
|---|---|---|
| 同屏持续 CSS 动画主角（A 层） | ≤1（可忽略的 ≤8px 状态脉冲点最多 6 个） | Hero 极光与 WebGL 丝带互斥，不同屏出现 |
| 同屏 Canvas | ≤1（仅 AI 思考粒子或游戏光爆，二者不同时） | 光爆结束后销毁 canvas 元素 |
| 同屏 WebGL 上下文 | ≤1（仅登录/活动 Hero） | 动态 `import()`，离开页面即 `destroy()` |
| 同屏玻璃浮层 | ≤3（`backdrop-filter` 元素） | 嵌套玻璃禁止；玻璃浮层内不再放玻璃子元素 |
| `backdrop-filter` 动画 | **禁止逐帧改变 blur 半径或背景位置** | 只淡入淡出 opacity；浮层关闭后 `display:none` 或移出合成 |
| `will-change` | 仅动画进行中的元素临时设置，动画结束移除 | 禁止常驻在列表行、表格单元格、全屏容器 |
| 合成层数量 | 主题引入的常驻合成层 ≤4 | 极光伪元素、浮层、进度流光、粒子 Canvas |
| 属性动画白名单 | `transform`、`opacity`、`color`、`background-color`、`border-color`、`box-shadow`（静态/短时）、`clip-path`（视图过渡） | 禁止动画 `width/height/top/left/margin/padding/font-size/backdrop-filter`；例：进度填充用 `scaleX()` 而非 `width` |
| 视口外与后台 | 全部 A 层动画与 Canvas 在 `IntersectionObserver` 离屏、`document.visibilityState !== 'visible'`、窗口失焦（可选）时暂停 | 恢复时从暂停帧继续，不重播入场 |
| DOM 规模 | 公共主题不增加额外 DOM；命令面板 >50 条结果虚拟滚动；粒子 200–600 个（Canvas 内绘制，非 DOM 节点） | 骨架行数 ≤6 |

### 9.3 材质与特效降级预算

| 条件 | 自动行为 | 验证 |
|---|---|---|
| 帧率连续 2s <40fps（可用 `requestAnimationFrame` 采样器，仅 Demo/可选） | 自动把 A 层降一级（L3→L2→L1），并提示「已根据性能降低动效」一次 | 不静默降级到 0；用户手动选择优先 |
| `navigator.deviceMemory ≤ 4` 或 `hardwareConcurrency ≤ 4` 或 `saveData` | `data-pct-tier="lite"`：实色回退、上限 L1、DPR 上限 1.5、不加载 Canvas/WebGL | 浏览器 DevTools 节流验证 |
| `prefers-reduced-transparency: reduce` 或不支持 `backdrop-filter` | 全部玻璃实色回退 + `--pct-shadow-3` | 强制模拟媒体特性验证 |
| `prefers-reduced-motion: reduce` | 有效档位 0；不启动 Canvas/WebGL；CSS 动画关闭 | DevTools Rendering → Emulate CSS media feature |
| WebGL 不可用或上下文丢失 | 回退 CSS 极光静态海报，不报错阻塞 | 禁用 WebGL 验证 |
| 页面卸载/路由离开 | 取消 rAF、移除事件监听、`IntersectionObserver.disconnect()`、释放 WebGL 上下文 | 内存快照无泄漏 |
| 头部资源顺序 | 内联防 FOUC 脚本 → `tokens.css` → `effects.css`（仅含所用特效） → 适配器；粒子/WebGL JS 全部 `import()` 懒加载 | Network 瀑布 |

### 9.4 性能自检清单（t4 与三项目接入必跑）

1. Lighthouse（桌面 + 移动模拟）：FCP/LCP/CLS/TBT/INP 相对基线无回退（CLS ≤0.05，目标 ≤0.02；INP p75 ≤150ms）。
2. Performance 录制 10s：登录极光、工作区静止、AI 运行态粒子、游戏光爆各一次；检查帧率、长任务（>50ms）、合成层、主线程脚本时间。
3. 强制 `prefers-reduced-motion: reduce`、`prefers-reduced-transparency: reduce`、禁用 WebGL、禁用 `backdrop-filter` 四种降级，确认无报错、无内容消失、对比度达标。
4. CPU 4× 节流 + 网络 Slow 4G：确认首屏可用、无字体外链、运行流畅阈值达标（主壳 `PerformanceObserver` 超阈值自动停帧，不出现用户可见档位/降级 UI）。
5. 连续切换主题 20 次：无闪烁、无内存增长（JS heap 稳定）、Canvas/WebGL 上下文数量不累加。

---

## 10. 无障碍规范（WCAG 2.2 AA）

### 10.1 硬门槛

| 项 | 要求 | 验证 |
|---|---|---|
| 正文对比度 | ≥4.5:1（≥18.66px 粗体或 ≥24px 大字 ≥3:1）；禁用文本不作信息载体 | §4.4 实测表 + t4 自动对比度自检 |
| 控件边界对比度 | ≥3:1 对相邻背景 | `--pct-border-control` 实测暗 3.30–4.08 / 亮 3.43–3.77（对 surface/base/hover 均达标） |
| 焦点可见 | 所有可聚焦元素 `:focus-visible` 显示 2px `--pct-focus-ring` outline（暗 8.24:1 / 亮 5.35:1），offset 2px；**永不** `outline: none` 不给替代 | DevTools 键盘 Tab 全流程 |
| 焦点顺序 | 与视觉顺序一致；打开浮层时焦点陷阱、关闭后归还触发元素；背景内容 `inert`；提供可见「跳转到主内容」`.skip-link`（OA 已有 `o2-design.css:392-393`） | 纯键盘走查 |
| 键盘可达 | 全部交互组件（含命令面板、Tabs、表格排序、Modal、Drawer、主题切换、暂停开关、停止生成）键盘可用；不依赖悬停才能显示关键操作 | 纯键盘走查 |
| 目标尺寸 | 桌面 ≥24×24px（WCAG 2.2 AA 2.5.8），推荐 ≥32×32；触屏 ≥40×40px；相邻目标间距或命中区 ≥8px | 尺寸检查 |
| 文字缩放 | 200% 浏览器缩放无内容截断、无横向滚动（数据表格允许自身横向滚动），布局不重叠 | 浏览器缩放至 200% |
| 不依赖颜色 | 状态、选中、涨跌、稀有度、错误均「文字 + 图标/形状 + 颜色」至少两重编码 | 灰度截图走查 |
| 动态内容 | 加载/流/阶段/结果使用 `aria-live="polite"`（错误用 `role="alert"`）；只播报阶段级变化，不逐 token 播报；动画容器 `aria-hidden="true"` | NVDA / 讲述人抽查 |
| 动效安全 | 系统 `prefers-reduced-motion: reduce` 强制 L0；可见「暂停动效」按钮；无 >3 次/秒频闪；不劫持滚动；无自动播放 >5s 且不可暂停的动画 | §6.6 降级矩阵 |
| 透明效果 | `prefers-reduced-transparency: reduce` 实色回退；不以玻璃压低文字对比度 | §4.6 测值 |
| 表单 | 标签可点击关联、必填文字标注、错误 `aria-invalid` + `aria-describedby`、错误摘要可聚焦（提交失败时） | 表单走查 |
| 语义结构 | `header/nav/main/aside/footer`、标题层级 h1→h2→h3 不跳级、表格 `<th scope="col\|row">`、列表 `<ul>/<ol>`、模态 `role="dialog" aria-modal` | 无障碍树检查 |
| 屏幕阅读器隐藏 | `.pct-sr-only` 标准 clip 方案；隐藏文本可被读出，装饰元素 `aria-hidden` | 讲述人抽查 |
| 语言与标题 | `<html lang="zh-CN">`、每页唯一 `<title>`；`meta[name="theme-color"]` 随主题更新 | HTML 检查 |

### 10.2 组件无障碍映射速查

| 组件 | 角色/属性 | 关键行为 |
|---|---|---|
| 命令面板 | `role="dialog" aria-modal="true"`、`combobox` + `aria-expanded/aria-controls/aria-activedescendant`、`listbox` + `option[aria-selected]`、`aria-live` 结果数 | 焦点陷阱、Esc、方向键、输入后焦点不丢 |
| 按钮 | 原生 `<button>`；图标按钮 `aria-label`；loading `aria-busy="true"`；禁用 `disabled` 或 `aria-disabled` | 焦点环、Enter/Space 触发、不靠 div 模拟 |
| 表格 | `<table>` + `<caption>`（视觉隐藏亦可）+ `<th scope>` + `aria-sort`；行选中 `aria-selected`；滚动容器 `role="region" tabindex="0" aria-label` | 键盘可滚动；排序按钮语义 |
| 进度 | `role="progressbar" aria-valuenow/min/max` 或 `aria-valuetext`（不确定态） | 可见百分比/阶段文字同步 |
| 状态点 | 与文字成对；`role="status"`（信息）/`role="alert"`（错误） | 脉冲仅装饰 |
| 骨架 | 父容器 `aria-busy="true"`，骨架 `aria-hidden="true"`，附带 `.pct-sr-only`「加载中」 | 不读骨架块 |
| 流式回答 | 容器 `role="log" aria-live="polite" aria-relevant="additions text"`（节流播报阶段而非逐字），光标 `aria-hidden` | 停止按钮可聚焦；停止后状态文字 |
| 粒子画布 | `<canvas aria-hidden="true">`，相邻文字提供状态 | Canvas 不是唯一信息载体 |
| 主题切换 | `role="radiogroup"` + `radio[aria-checked]` 或按钮组 `aria-pressed` | 切换后播报「已切换到暗色主题」 |
| 暂停开关 | `<button aria-pressed="true\|false">` + 可见文字「暂停动效」/「播放动效」 | 与系统 reduce 独立工作 |
| 图表 | ECharts 容器 + 相邻文字摘要 + 可切换数据表（`<details>` 或 Tab） | 色板不唯一编码；reduce 时动画关闭 |

### 10.3 无障碍自检流程（t4 必做）

1. 自动化：axe-core（或 Lighthouse Accessibility）在亮/暗、三场景、reduce 模式下均 0 个 critical/serious 问题。
2. 键盘：仅用 Tab/Shift+Tab/Enter/Space/Esc/方向键完成「打开命令面板 → 搜索 → 选择 → 切换主题 → 暂停动效 → 打开模态 → 关闭归还焦点」全流程。
3. 屏幕阅读器：Windows 讲述人或 NVDA 走查命令面板、AI 运行状态、表单错误、图表摘要。
4. 灰度/色盲：页面截图去色，确认所有状态、选中、涨跌、稀有度仍可分辨。
5. 动效：系统开启「减少动画」、点击暂停按钮、低端节流三种条件下逐一确认 §6.6 矩阵生效，且数据更新与必要反馈未被阻断。

---

## 11. 接入契约与落地路线

### 11.1 公共包结构与职责

```
packages/shared-pc-theme/
├── tokens/
│   ├── tokens.json                 # 唯一事实来源：颜色/几何/动效/字体/场景槽位
│   └── tokens.css                  # 由 tokens.json 生成，含暗亮、三skin、降级规则
├── effects/
│   ├── effects.css                 # 28 项特效中的 CSS 部分（极光/玻璃/shimmer/发光/视图过渡等）
│   └── particles.js                # 原生 Canvas 2D 思考粒子与光爆，动态 import()
├── components/
│   └── pct.css                     # .pct-* 组件样式（按钮/输入/卡/表格/命令面板/浮层等）
├── charts/
│   └── echarts-theme.json          # ECharts 6 registerTheme 的 pct-dark / pct-light
├── adapters/
│   ├── oa4rust/theme.css           # 反向别名映射 + AppShell 命令面板视觉覆盖
│   ├── laiyipao/theme.css          # 反向别名映射 + admin 玻璃/按钮/骨架覆盖
│   └── augmentor/theme.ts          # antd ConfigProvider theme.token 映射
├── theme-init.js                   # 内联防 FOUC 引导脚本（压缩后 ≤1KB）
├── README.md                       # 接入步骤、属性约定、降级说明
└── package.json                    # zero-runtime-dependency（仅 peer: echarts/antd 可选）
```

**职责边界**：公共包只提供令牌、样式、辅助脚本与适配器，**不接管业务组件的状态与逻辑**；命令面板/主题切换/暂停开关的 DOM 与事件可沿用三项目现有实现，公共包提供类名与 ARIA 契约（§7.8、§7.13）。不引入 three.js、GSAP、Framer Motion 等重运行时依赖。

### 11.2 根属性、持久化与初始化契约

| 属性 | 取值 | 含义 | 默认 |
|---|---|---|---|
| `data-pct-theme` | `dark` \| `light` | 已解析的具体主题（不用 `system` 值，避免 CSS 歧义） | 按 `prefers-color-scheme` |
| `data-pct-scene` | `oa` \| `game` \| `ai` | 场景皮肤，决定 accent/glow/spectrum 槽位 | 按项目 |
| `data-pct-motion` | `0` \| `1` \| `2` \| `3` | 用户/项目显式强度档位；`reduce` 时有效档位强制 0 | 场景默认：oa 1 / game 2 / ai 1 |
| `data-pct-material` | `glass` \| `solid` | 材质偏好；`solid` 关闭玻璃与氛围光 | `glass` |
| `data-pct-paused` | `true` \| 缺席 | 暂停 A 层氛围动画（B/C 照常） | 缺席（运行） |
| `data-pct-zone` | `calm` \| `expressive` \| `run` | 子树强度上限/运行态；可嵌套，子节点取更严格者 | 缺席（按场景默认） |
| `data-pct-tier` | `full` \| `lite` | 设备能力分级；`lite` 上限 L1、实色、无 Canvas/WebGL | `full` |
| `data-pct-ambient` | （标记类 `.pct-ambient`） | 供暂停开关冻结的动画元素标记 | — |

**有效档位计算（JS 与 CSS 一致）**

```
effectiveMotion = prefersReducedMotion ? 0
                : clamp(userMotion ?? sceneDefault, 0, zoneCap ?? 3, tier === 'lite' ? 1 : 3)
```
其中 `zoneCap`：`calm = 1`、`expressive = 3`、`run = 3`（但 A 层 L3 仅限运行态/品牌时刻）；`userMotion` 为用户显式选择，未选择时取场景默认；`prefersReducedMotion` 优先级最高且只读，不改写用户存储值。

**持久化**：`localStorage["pct-theme"]` 保存 JSON：`{ "theme": "dark|light|system", "scene": "oa|game|ai", "motion": 0|1|2|3|null, "material": "glass|solid", "paused": false, "reducedCelebration": false }`。`motion=null` 表示跟随场景默认。写入失败（隐私模式）时静默降级为内存态。

**防 FOUC 引导**：优先在 `<head>` 内联极简脚本（≤1KB，先于任何样式表）读取存储与系统偏好，立即给 `<html>` 设置 `data-pct-theme/scene/motion/material/paused/tier` 与 `meta[name="theme-color"]`；脚本只做属性设置，不阻塞渲染，无外部依赖。**laiyipao 因 CSP `script-src 'self'` 禁止内联脚本，必须在 `main.ts` 最早处同步执行引导，接受至多一帧过渡**，不得为引导放宽 CSP。oa4rust 同步维护既有 `data-theme`，augmentor 在 `main.tsx` 渲染前执行。

### 11.3 三项目接入步骤

| 项目 | 步骤 | 风险与注意 |
|---|---|---|
| **oa4rust** | ① 引入 `tokens.css` + `effects.css` + `pct.css` + `adapters/oa4rust/theme.css`；② 在 `index.html` 最早处同步读 `pct-theme` 并写根属性（≤1KB 内联脚本，不改 CSP）；③ `AppShell.vue` 顶栏加主题切换 + 暂停开关，命令面板套 `.pct-command` 结构（保留 `data-oa-command-search` 与现有焦点逻辑）；④ 登录页加 `.pct-aurora`（L1 静态）+ 实底登录卡（§4.6 禁用玻璃）；⑤ 工作区卡片/表格/骨架/命令面板新增 `.pct-*` 类，`zone="calm"` 覆盖表单；⑥ `o2-design.css` 现有变量不动，由适配器做反向别名，不删原有 `@media (prefers-reduced-motion: reduce)`（:433）与 `.skip-link`（:392） | 不破坏 `--ai-grid-unit`（:242）与命令面板既有 `role`/键盘逻辑；既有 `.glass-card` 与新增 `.pct-card` 并存需逐页核对视觉回归 |
| **laiyipao** | ① 引入公共样式与 `adapters/laiyipao/theme.css`；② 在 `main.ts` 最早处执行引导（CSP `script-src 'self'` 禁止内联脚本，见 §11.2）；③ 适配器把 `--pct-*` 反向指向 `--lyp-accent`/`--el-fire` 生成 GAME 皮肤槽位，不动既有变量；④ 顶栏/命令面板用强玻璃、登录卡实底，后台表格与配置表单实底 + `zone="calm"`；⑤ 活动 Hero 接入极光（可选 WebGL）；⑥ 发布/达成加单次光爆（可关）；⑦ `main.css` 既有 reduce（:385,471）与 `@supports` 回退（:495）保留 | 移动底栏实底，不用玻璃；触控目标 ≥40px；Element Plus 覆盖需检查组件弹出层父级；既有橙底白字修复列 §13 Q4 |
| **augmentor** | ① 引入公共样式与 `adapters/augmentor/theme.ts`；② 在 `main.tsx` 渲染前执行引导；③ `ConfigProvider` 既有 token 同步到 `--pct-*`（暗/亮 AI 皮肤），保留 `zhCN`；④ 新增图表走 ECharts 主题 `pct-dark`/`pct-light`，`QualityChart.tsx:48` 既有硬编码色首期不动（列 §13 Q4）；⑤ 运行态接入 `.pct-orb` / `.pct-stream` / `.pct-progress-glow` / 停止按钮 / 暂停开关（`zone="run"`）；⑥ 设置区 `zone="calm"`；⑦ 可选新建命令面板（P1） | 公共组件亮色主蓝 `#0958D9` 与既有 AntD `#1677FF` 并存需核对交互态；流式文本不逐 token 播报；图表必须配文字摘要 |

### 11.4 落地路线与门禁

| 阶段 | 任务 | 产出 | 门禁 |
|---|---|---|---|
| t1/t2（已完成） | 全网 2026 趋势研究、三项目现状审计 | 两份研究报告（docs/design/） | 已由 captain 验收 |
| **t3（本规范）** | 统一设计系统规范 | 本文件 | §14 验收核对清单全通过；对比度实测可复算 |
| **t4（下一步）** | 可交互本地示例（Demo） | 单页/静态站点，遵循 §12 | 用户验收满意；§12 全部演示项与 §9/§10 自检通过 |
| 决策点 | 用户决定是否应用到三项目、选哪些皮肤/特效档位/范围 | §13 待决策项定稿 | 用户明确确认 |
| t5+（可选） | 逐项目接入（建议顺序：oa4rust → laiyipao → augmentor） | 适配器 PR + 视觉回归截图 | 每个项目独立走 §9/§10 自检与人工走查 |

**不预先应用**：本规范与 t4 示例阶段**不修改**三项目任何源码；用户满意后再按决策点逐项目落地。

### 11.5 版本与兼容

- 浏览器基线：Chrome/Edge ≥120、Safari ≥17、Firefox ≥121；`@supports` 渐进增强，不支持项按 §6.6 降级矩阵回退静态最终态。
- `tokens.json` 为唯一真源，`tokens.css` 由脚本生成；新增令牌必须同步更新 §3.4 表与附录 A，禁止在业务代码里新增未登记的颜色/时长。
- 版本语义：令牌增删为 minor，对比度/无障碍规则变更为 major（需重新走 §9/§10 自检）。

---

## 12. 可交互本地示例（t4）验收清单

供 demo-builder 实现；示例定位为**本地可交互主题实验室**，不是三项目的真实页面改版。所有效果用本规范令牌与类名实现，不引入重依赖。

### 12.1 全局控制条（必须常驻可见）

| 控件 | 选项 | 行为 |
|---|---|---|
| 场景切换 | OA 办公后台／游戏后台／AI 工作台 | 切换 `data-pct-scene` 与场景默认档位、展示对应组件与特效组合 |
| 深浅主题 | 暗色／亮色／跟随系统 | 切换 `data-pct-theme`，带 View Transition 圆形扩散（L2+，非 reduce） |
| 动效强度 | L0 静止／L1 静谧／L2 律动／L3 生成 | 显式 `data-pct-motion`，覆盖场景默认；reduce 时锁定 L0 并提示 |
| 材质 | 玻璃／实色 | `data-pct-material`；实色下玻璃与光晕回退 |
| 暂停动效 | 暂停／播放 | `data-pct-paused`，A 层冻结、B/C 照常；按钮 `aria-pressed` |
| 降级模拟 | 减少动效／减少透明／低端 lite／无 backdrop-filter／无 WebGL | 用类名/属性模拟 §6.6 矩阵，便于实时验证降级 |
| 检查面板 | 对比度自检／性能提示 | 显示关键文本对当前背景的实测对比度与 PASS/FAIL；显示当前有效档位、降级原因 |

### 12.2 三场景必须演示的内容

**OA 办公后台（默认 L1）**
- 登录页/空态 Hero：静态极光 + 实底登录卡（§4.6 禁用玻璃）+ Geist Serif 标题 + 表单（含错误态、loading 态、焦点态）。
- 工作区外壳：顶栏（Logo、命令面板触发器、主题/暂停开关、头像）、侧栏（240px，激活态 3px 指示条）、面包屑、页面标题。
- 数据区：KPI 卡（首次数字滚动一次 + 轮询刷新不滚动）、发丝线表格（hover 不变行高、选中行三重编码、排序、批量操作栏）、发丝线骨架、空态、Toast、Modal、Drawer、Tabs、分页、表单校验。
- 命令面板 ⌘K：完整 §7.8 结构、搜索过滤、分组、键盘导航、焦点归还；强玻璃背板。
- 长任务进度流光 + 阶段文字 + 取消按钮。

**游戏后台（默认 L2）**
- 活动 Hero：极光 + Geist Pixel 赛季微标签 + Geist Serif 标题 + 静态稀有度徽标（N/R/SR/SSR，图标+文字+光晕三编码）。
- 配置表单区（`zone="calm"`）：实底卡、表单控件、奖励表、开关、危险操作确认 Modal（无粒子/无 tilt）。
- 发布/达成按钮：进度流光 + 完成后单次光爆/Confetti（可关，≤1.2s，暂停/reduce 不播）。
- 卡片 Spotlight（hover 跟手）与活动卡 3D tilt（≤4°，L2+ 精确指针）。
- ECharts 示例（留存/流水）+ 文字摘要与数据表切换。

**AI 工作台（默认 L1，运行态局部 L3）**
- 胶囊输入框：聚焦旋转渐变描边（L2+，`@property` 回退静态边框）+ 发送按钮（实底/描边合规方案）。
- 完整运行态流程（§7.11）：发送 → 思考粒子簇（Canvas 2D，阶段文字 + 停止按钮）→ 流式回答（呼吸光标、底部锚定）→ 完成/停止/失败三分支；暂停开关开启时粒子冻结但文本继续更新。
- 数据质量与流转可视化：矩阵图/弦图/蜂群/断轴（至少 2 种）+ 文字摘要 + 数据表切换。
- 模型 KPI 与 Geist Pixel 微标签（Token 计数、版本号、延迟）。

### 12.3 验收判定

1. 三场景 × 暗/亮 = 6 种组合（令牌均已定义），视觉一致、对比度全部达标（§4.4/§4.6），无内容消失或溢出；三项目实际首期启用范围按 §3.3 注①与 Q3 决策。
2. L0–L3 切换每档可肉眼分辨且符合 §6.2 表；`reduce` 强制 L0。
3. 暂停开关演示：极光/粒子/脉冲/进度流光冻结，按钮 hover、数字更新、图表更新、流式文本继续（§6.6）。
4. 降级模拟（减少透明、lite、无 backdrop-filter、无 WebGL）全部回退到规范指定静态态，无报错。
5. 组件画廊覆盖 §7.1 的 P0 组件及每个组件的默认/hover/focus/active/loading/disabled/error/empty 状态。
6. 纯键盘可完成核心流程；命令面板与模态焦点陷阱、Esc、归还焦点正确。
7. 性能自检（§9.4）与无障碍自检（§10.3）通过；示例页面自身无外链字体/CDN。
8. 示例提交后由 captain/用户审阅，作为是否应用三项目的决策依据。

---

## 13. 开放问题与待决策项（Q1–Q8）

| 编号 | 问题 | 当前默认（本规范采用） | 需谁决策 | 影响 |
|---|---|---|---|---|
| Q1 | 用户是否满意 t4 示例，并决定是否应用到三个项目、应用哪几个 | 暂不应用；仅产出规范与本地示例 | 用户 | 决定 t5+ 是否启动及范围 |
| Q2 | Geist 系列字体是否随包本地分发（需确认许可与打包体积） | 仅声明字体族名 + 系统回退，**0 外链下载** | 用户/captain | 影响 Display/Pixel/Mono 的还原度；若不分发则中文回退宋体、像素标签回退等宽 |
| Q3 | 三项目是否均提供暗亮双主题，还是仅 OA/AI 提供亮色、游戏后台保持暗色 | 三场景 × 暗/亮 = 6 组合令牌均已定义，首期三端均可启用（§3.3 注①） | 用户 | 影响 laiyipao 亮色品牌橙替换方案（§8.3）落地范围 |
| Q4 | 是否同步修复既有组件的两处品牌色对比度缺口（laiyipao 暗底按钮改深色字、augmentor 亮色改深蓝） | 首期**不改既有组件**；公共 `.pct-*` 组件按 §3.3 合规槽位实现（§8.5） | 用户 | 若不接受同步修复则保留既有基线并记录 WCAG 例外；若接受则单独排期逐项目修复 |
| Q5 | 默认动效档位与用户可调强度 | OA L1／游戏 L2／AI L1；显式选择持久化；reduce 强制 L0 | 用户 | 影响 Demo 初始观感与三项目接入默认体验 |
| Q6 | augmentor 是否新建命令面板（当前未确认其已有） | 列为 P1（可选），t4 中 AI 场景演示命令面板能力 | 用户/captain | 影响 augmentor 接入工作量 |
| Q7 | 特效实现技术栈（是否允许轻量 Canvas/WebGL） | 原生 Canvas 2D + WebGL2 按需动态加载，**禁用 three.js/GSAP/Framer Motion/背景视频** | captain | 影响包体积与性能预算（§9.1） |
| Q8 | 公共包发布形态（monorepo workspace 包 vs 仅复制 CSS 令牌） | 建议 `packages/shared-pc-theme` workspace 包，零运行时依赖 | captain | 影响三项目构建配置改动面 |

**已由本规范定稿、无需再议的取舍**：玻璃仅浮层白名单；数据动效只在首次/单次结果播放；暂停按钮与系统 reduce 双保险；状态多编码；不修改三项目业务组件内部状态逻辑；命令面板以 OA 现有实现为行为参照（§7.8）。

---

## 14. 验收核对清单

### 14.1 本规范（t3）交付核对

- [x] 覆盖 2026 趋势与三项目现状，明确统一范围与不改动边界（§0–§2）
- [x] 定义三项目共用令牌架构、根属性、场景槽位、暗亮主题与包形态（§3）
- [x] 暗/亮/三皮肤完整色值 + 玻璃/渐变/对比度实测表（§4）
- [x] 8px 栅格、圆角、间距、尺寸、阴影、层级、字体与排版尺度（§5）
- [x] 动效三层模型、L0–L3、时长缓动、28 项特效清单与禁用项、暂停机制与降级矩阵（§6）
- [x] 组件视觉规范（P0 组件 + 命令面板/游戏/AI/OA/主题切换/图标/文案）（§7）
- [x] 现有资产逐项延续与升级点、反向别名映射、冲突裁决（§8）
- [x] 性能预算与自检清单（§9）
- [x] WCAG 2.2 AA 无障碍规范与自检流程（§10）
- [x] 接入契约、路线与门禁（§11）
- [x] t4 可交互示例验收清单（§12）
- [x] Q1–Q8 开放问题与默认建议（§13）
- [x] 附录 A 令牌参考实现（CSS 片段）与附录 B 术语/引用

### 14.2 t4 示例验收核对（供 demo-builder 与 captain）

> v4 已获用户验收；以下带「档位/材质/降级模拟」的旧条目仅归档历史 v3 验证口径，v5 落地以 §14.4 与 [unified-pc-shell-contract.md](./unified-pc-shell-contract.md) 为准。

- [ ] 全局控制条覆盖场景/主题/强度/材质/暂停/降级模拟/检查面板（§12.1）
- [ ] 三场景核心内容与 P0 组件画廊齐全（§12.2）
- [ ] 6 种场景×主题组合对比度达标、无溢出（§12.3 第 1 条）
- [ ] L0–L3 可分辨、reduce 强制 L0（§12.3 第 2 条）
- [ ] 「暂停动效」演示 A 层冻结而 B/C 照常（§12.3 第 3 条）
- [ ] 降级矩阵模拟全部回退静态最终态（§12.3 第 4 条）
- [ ] 键盘/焦点/ARIA 与命令面板契约通过（§12.3 第 6 条、§10.3）
- [ ] 性能与无障碍自检通过、无外链字体/CDN（§12.3 第 7 条）

### 14.3 三项目接入验收核对（用户决策后）

- [ ] oa4rust：既有变量零改动、命令面板视觉升级且交互逻辑未破坏；登录极光与工作区 calm（§8.2）
- [ ] laiyipao：既有 `--lyp-*`/`--el-*` 契约不破；公共按钮合规、后台实底与活动 Hero 分层；庆祝可关；既有橙底白字按 Q4 决策（§8.3）
- [ ] augmentor：既有 antd token 同步到 `--pct-*`；新增图表走 ECharts 主题；AI 运行态与设置区分层；既有硬编码色按 Q4 决策（§8.4）
- [ ] 三项目均通过 §9.4 性能自检与 §10.3 无障碍自检

### 14.4 v5 五端统一主壳验收核对（用户已验收 v4 后）

- [ ] 五端（oa4rust desktop、oa4rust/mobile H5、laiyipao/admin、laiyipao/miniapp H5、augmentor/web）均接入共享 `--pct-*` 令牌与品牌语义只读守卫（§15.1）
- [ ] 三 PC 端同源 iframe 挂载，统一主壳导航/命令面板与 `pct-shell` v1 `postMessage` 主题同步通过 origin 与幂等校验（§15.2）
- [ ] 两端 uni-app 仅 H5 接入，不注入 PC 专属玻璃层，底层自动兜底生效且无降级选项 UI（§15.3）
- [ ] 契约测试保留 CSP/对比度/a11y/性能预算/品牌语义硬守卫，仅放宽 [unified-pc-shell-contract.md](./unified-pc-shell-contract.md) §5.3 清单并新增该契约 §5.4 白名单与令牌一致性守卫（§15.3）

---

## 15. 五端统一主壳与 GLASS 满档落地补丁（v1.1 / v5）

> 本节为 v4 用户验收与「统一主壳 + 子应用挂载」决策后的权威补丁；完整契约、消息类型、逐条测试放宽清单见 [unified-pc-shell-contract.md](./unified-pc-shell-contract.md)。

### 15.1 五端范围与分层

| 端 | 技术栈与既有 base | 本次角色 |
|---|---|---|
| `oa4rust/frontend/apps/desktop` | Vue 3 + Tailwind v4；`/oa4rust/` | 同源 iframe 挂载；`data-pct-scene="oa"` |
| `oa4rust/mobile` | uni-app H5；`/oa4rust-h5/` | **只覆盖 H5**；共享 `--pct-*` 语义子集，不注入 PC 玻璃层 |
| `laiyipao/admin` | Vue 3 + Element Plus；`/laiyipao-admin/` | 同源 iframe 挂载；`data-pct-scene="game"`；CSP meta 与按需加载不动 |
| `laiyipao/miniapp` | uni-app H5；默认 `/` | **只覆盖 H5**；共享 `--pct-*` 语义子集，不注入 PC 玻璃层，不改 `target: 'es2020'` |
| `augmentor/web` | React + AntD + ECharts；`VITE_BASE \|\| '/'` | 同源 iframe 挂载；`data-pct-scene="ai"`；部署注入 `VITE_BASE=/augmentor/` |

**双轴分层**：所有权轴 = ① 品牌语义层（既有 `--lyp-*`/`--el-*`/`--canvas`/`--brand`/`--color-*`/`--ai-*`／AntD token，只读真源）→ ② 共享 `--pct-*`（`tokens.json` → `tokens.css`，v4 的 149 个键为最小基线）→ ③ PC 专属玻璃层（`.pct-glass`／`.pct-glass-strong`／`.pct-aurora`，仅三 PC 端）。生成轴沿用 §3.1；反向别名方向固定为 `--pct-x: var(--既有变量)`，适配器只允许定义 `--pct-*` 与 `.pct-*`。

**满档固定**：极光玻璃满档、常规玻璃暗 `.68`／亮 `.78`、强玻璃暗 `.86`／亮 `.92` + `--pct-scrim`、`blur(18px) saturate(160%)`；登录卡／表格／表单／移动底栏保持实底；自动兜底到 `--pct-glass-solid-fallback`（暗 `#161B27`／亮 `#FFFFFF`）；**UI 不暴露降级选项**（详见 [unified-pc-shell-contract.md](./unified-pc-shell-contract.md) §2.3）。

### 15.2 主壳路由与主题同步

- 单一同源主壳 `11.4 落地路线与门禁/` 统一导航、命令面板与主题权威；`/apps/oa4rust`、`/apps/laiyipao-admin`、`/apps/augmentor` 分别挂载 `/oa4rust/`、`/laiyipao-admin/`、`/augmentor/`。两端 H5 默认顶层同源导航（部署代理到独立子路径后可升级为 iframe）。
- 同源 iframe + `postMessage`（`protocol: 'pct-shell'`、`version: 1`）：`pct:ready`／`pct:theme-sync`／`pct:theme-state`／`pct:navigate`／`pct:command`；严格校验 `event.origin === location.origin`、`event.source` 为直接父/子窗口，消息幂等；主壳不得直接读写 iframe DOM/store；部署层下发 `frame-ancestors 'self'`，不改各端既有 CSP 源码。
- 持久化收敛为 `localStorage["pct-theme"] = { theme, scene, paused }`，不写 `motion`/`material`；各端既有主题持久化键不动；`data-pct-motion`／`data-pct-material`／`data-pct-tier` 仅作 CSS 内部自动兜底，不经消息与 UI 切换。

### 15.3 H5 兼容边界与契约测试升级

- **uni-app H5**：公共包不得写 `rpx`（由 uni-app 编译期换算），不写裸元素/`*`/`!important`（自动兜底除外），不引入 `.pct-glass` 强玻璃、Canvas/WebGL/three.js；兼容表与自动兜底见 [unified-pc-shell-contract.md](./unified-pc-shell-contract.md) §4；`App`／小程序端本次零改动。
- **测试升级五原则**：只放宽僵化断言不删守卫；保留 CSP／对比度／a11y／运行流畅／品牌语义五类硬守卫（体积类上限按 m00833 由 t15 取消，只记录实测）；公共层与业务层分账；测试与适配器同 PR；全绿口径不变。
- **放宽**：`C9.designSystemConvergence.contract.test.ts:86` 的 `toEqual(['o2-design.css'])`、`:91` 的 `toBeGreaterThanOrEqual(555)`、`designTokens.ratchet.contract.test.ts` 的逐文件 `PX_MAX`、`hardcodedColors.contract.test.ts` 的 Vue `<style>` 色值扫描、bundle/distro 体积上限全部取消（改只记录实测）。
- **新增**：公共层白名单守卫、令牌一致性守卫（149 键基线／暗亮同名／场景槽位白名单／对比度复算）、主壳协议与「无降级选项 UI」守卫、主壳 `IntersectionObserver` + `PerformanceObserver` 运行流畅守卫（INP p75 ≤150ms／CLS ≤0.05／长任务 ≤50ms／离屏即停／0 webfont／0 外链）、uni-app H5 兼容守卫；逐条清单见 [unified-pc-shell-contract.md](./unified-pc-shell-contract.md) §5。

---

## 附录 A：公共令牌参考实现（tokens.css 关键片段）

以下为 `tokens.json` 生成结果的语义参考，供 t4 直接落地；完整列表以 §3.4/§4 表格为准。**落地时不得把动画总闸写成无作用域的 `*`**，必须收窄到 `.pct-*`／`[data-pct-*]`。

```css
:root[data-pct-theme="dark"] {
  color-scheme: dark;
  --pct-bg-base: #0A0D14;
  --pct-bg-subtle: #0F131C;
  --pct-bg-elevated: #151A25;
  --pct-surface: #161B27;
  --pct-surface-hover: #1C2333;
  --pct-surface-active: #222B3D;
  --pct-surface-solid: #161B27;
  --pct-text-primary: #F3F6FB;
  --pct-text-secondary: #B6C1D4;
  --pct-text-tertiary: #8A97AD;
  --pct-text-disabled: #5B6679;
  --pct-border-hairline: rgba(255, 255, 255, .08);
  --pct-border-strong: rgba(255, 255, 255, .14);
  --pct-border-control: #64748B;
  --pct-scrim: rgba(4, 6, 10, .72);
  --pct-focus-ring: #8AB4FF;
  --pct-success: #34D399;
  --pct-warning: #FBBF24;
  --pct-danger: #F87171;
  --pct-info: #60A5FA;
  --pct-success-fill: #15803D;
  --pct-warning-fill: #FBBF24;
  --pct-danger-fill: #DC2626;
  --pct-info-fill: #1D4ED8;
  --pct-spectrum-cyan: #22D3EE;
  --pct-spectrum-blue: #4F7CFF;
  --pct-spectrum-violet: #8B5CF6;
  --pct-spectrum-pink: #F472B6;
  --pct-spectrum-amber: #FBBF24;
  --pct-glass-bg: rgba(18, 24, 36, .68);
  --pct-glass-bg-strong: rgba(14, 19, 30, .86);
  --pct-glass-border: rgba(255, 255, 255, .10);
  --pct-glass-highlight: rgba(255, 255, 255, .14);
  --pct-glass-blur: blur(18px) saturate(160%);
  --pct-glass-shadow: 0 24px 64px -16px rgba(0, 0, 0, .70), inset 0 1px 0 rgba(255, 255, 255, .10);
  --pct-glass-solid-fallback: #161B27;
  --pct-skeleton-base: #1C2333;
  --pct-shimmer-shine: rgba(148, 163, 184, .16);
  --pct-shadow-1: inset 0 1px 0 rgba(255, 255, 255, .04), 0 1px 2px rgba(0, 0, 0, .40);
  --pct-shadow-2: 0 12px 32px -12px rgba(0, 0, 0, .60);
  --pct-shadow-3: 0 24px 64px -16px rgba(0, 0, 0, .70);
  --pct-chart-1: #5B8CFF;
  --pct-chart-2: #22D3EE;
  --pct-chart-3: #8B5CF6;
  --pct-chart-4: #F472B6;
  --pct-chart-5: #FBBF24;
  --pct-chart-6: #34D399;
}

:root[data-pct-theme="light"] {
  color-scheme: light;
  --pct-bg-base: #F5F4F1;
  --pct-bg-subtle: #EEECE7;
  --pct-bg-elevated: #FFFFFF;
  --pct-surface: #FFFFFF;
  --pct-surface-hover: #F7F6F3;
  --pct-surface-active: #EFEDE8;
  --pct-surface-solid: #FFFFFF;
  --pct-text-primary: #16181D;
  --pct-text-secondary: #4B5160;
  --pct-text-tertiary: #636A78;
  --pct-text-disabled: #A3A9B5;
  --pct-border-hairline: rgba(22, 24, 29, .08);
  --pct-border-strong: rgba(22, 24, 29, .16);
  --pct-border-control: #7C8491;
  --pct-scrim: rgba(22, 24, 29, .42);
  --pct-focus-ring: #2F5FE8;
  --pct-success: #15803D;
  --pct-warning: #B45309;
  --pct-danger: #DC2626;
  --pct-info: #1D4ED8;
  --pct-success-fill: #15803D;
  --pct-warning-fill: #B45309;
  --pct-danger-fill: #DC2626;
  --pct-info-fill: #1D4ED8;
  --pct-spectrum-cyan: #0891B2;
  --pct-spectrum-blue: #2F5FE8;
  --pct-spectrum-violet: #6D3FE0;
  --pct-spectrum-pink: #DB2777;
  --pct-spectrum-amber: #D97706;
  --pct-glass-bg: rgba(255, 255, 255, .78);
  --pct-glass-bg-strong: rgba(255, 255, 255, .92);
  --pct-glass-border: rgba(22, 24, 29, .10);
  --pct-glass-highlight: rgba(255, 255, 255, .90);
  --pct-glass-blur: blur(18px) saturate(160%);
  --pct-glass-shadow: 0 24px 64px -16px rgba(22, 24, 29, .18), inset 0 1px 0 rgba(255, 255, 255, .90);
  --pct-glass-solid-fallback: #FFFFFF;
  --pct-skeleton-base: #EFEDE8;
  --pct-shimmer-shine: rgba(22, 24, 29, .06);
  --pct-shadow-1: 0 1px 2px rgba(22, 24, 29, .06);
  --pct-shadow-2: 0 8px 24px -8px rgba(22, 24, 29, .12);
  --pct-shadow-3: 0 24px 64px -16px rgba(22, 24, 29, .18);
  --pct-chart-1: #2F5FE8;
  --pct-chart-2: #0A768C;
  --pct-chart-3: #6D3FE0;
  --pct-chart-4: #DB2777;
  --pct-chart-5: #B45309;
  --pct-chart-6: #15803D;
}

/* 场景槽位（暗） */
:root[data-pct-theme="dark"][data-pct-scene="oa"] {
  --pct-accent-fill: #818CF8; --pct-accent-hover: #A5B4FC;
  --pct-on-accent: #0B1020; --pct-accent-ink: #A5B4FC;
  --pct-accent-soft: rgba(129, 140, 248, .16); --pct-accent-glow: rgba(129, 140, 248, .35);
  --pct-accent-2: #22D3EE; --pct-aurora-opacity: .22; --pct-glow-strength: .35;
}
:root[data-pct-theme="dark"][data-pct-scene="game"] {
  --pct-accent-fill: #FF6B35; --pct-accent-hover: #FF8659;
  --pct-on-accent: #1A0E07; --pct-accent-ink: #FF8659;
  --pct-accent-soft: rgba(255, 107, 53, .18); --pct-accent-glow: rgba(255, 107, 53, .35);
  --pct-accent-2: #C9A7FF; --pct-aurora-opacity: .55; --pct-glow-strength: .90;
}
:root[data-pct-theme="dark"][data-pct-scene="ai"] {
  --pct-accent-fill: #1677FF; --pct-accent-hover: #4096FF;
  --pct-on-accent: #0B1020; --pct-accent-ink: #4096FF;
  --pct-accent-soft: rgba(22, 119, 255, .16); --pct-accent-glow: rgba(22, 119, 255, .32);
  --pct-accent-2: #8B5CF6; --pct-aurora-opacity: .45; --pct-glow-strength: .80;
}

/* 场景槽位（亮） */
:root[data-pct-theme="light"][data-pct-scene="oa"] {
  --pct-accent-fill: #4F46E5; --pct-accent-hover: #4338CA;
  --pct-on-accent: #FFFFFF; --pct-accent-ink: #4338CA;
  --pct-accent-soft: rgba(79, 70, 229, .12); --pct-accent-glow: rgba(79, 70, 229, .18);
  --pct-accent-2: #0E7490; --pct-aurora-opacity: .16; --pct-glow-strength: .25;
}
:root[data-pct-theme="light"][data-pct-scene="game"] {
  --pct-accent-fill: #C2410C; --pct-accent-hover: #B93A08;
  --pct-on-accent: #FFFFFF; --pct-accent-ink: #B93A08;
  --pct-accent-soft: rgba(194, 65, 12, .10); --pct-accent-glow: rgba(194, 65, 12, .18);
  --pct-accent-2: #7C3AED; --pct-aurora-opacity: .38; --pct-glow-strength: .55;
}
:root[data-pct-theme="light"][data-pct-scene="ai"] {
  --pct-accent-fill: #0958D9; --pct-accent-hover: #0747B8;
  --pct-on-accent: #FFFFFF; --pct-accent-ink: #0958D9;
  --pct-accent-soft: rgba(22, 119, 255, .10); --pct-accent-glow: rgba(22, 119, 255, .16);
  --pct-accent-2: #6D3FE0; --pct-aurora-opacity: .32; --pct-glow-strength: .50;
}

/* 公共几何、动效与字体（不随主题变化） */
:root {
  --pct-radius-xs: 6px; --pct-radius-sm: 8px; --pct-radius-md: 12px;
  --pct-radius-lg: 16px; --pct-radius-xl: 20px; --pct-radius-2xl: 28px;
  --pct-radius-full: 9999px;
  --pct-grid-unit: 8px;
  --pct-space-1: 4px; --pct-space-2: 8px; --pct-space-3: 12px;
  --pct-space-4: 16px; --pct-space-5: 20px; --pct-space-6: 24px;
  --pct-space-8: 32px; --pct-space-10: 40px; --pct-space-12: 48px;
  --pct-topbar-h: 56px; --pct-sidebar-w: 240px; --pct-sidebar-collapsed-w: 64px;
  --pct-bottombar-h: 56px; --pct-content-max: 1600px;
  --pct-control-sm: 28px; --pct-control-md: 32px; --pct-control-lg: 40px;
  --pct-row-compact: 36px; --pct-row-default: 40px; --pct-row-relaxed: 48px;
  --pct-command-w: 680px; --pct-drawer-w: 480px;
  --pct-z-sticky: 200; --pct-z-dropdown: 300; --pct-z-overlay: 900;
  --pct-z-modal: 1000; --pct-z-command: 1050; --pct-z-toast: 1100; --pct-z-skip: 1200;
  --pct-dur-1: 100ms; --pct-dur-2: 160ms; --pct-dur-3: 240ms;
  --pct-dur-4: 360ms; --pct-dur-5: 600ms; --pct-dur-celebrate: 900ms;
  --pct-dur-ambient: 24s; --pct-stagger: 40ms;
  --pct-ease-out: cubic-bezier(0.22, 1, 0.36, 1);
  --pct-ease-in: cubic-bezier(0.4, 0, 1, 1);
  --pct-ease-in-out: cubic-bezier(0.65, 0, 0.35, 1);
  --pct-ease-spring: cubic-bezier(0.34, 1.56, 0.64, 1);
  --pct-motion-scale: 1;
  --pct-focus-width: 2px; --pct-focus-offset: 2px; --pct-hit-min: 24px;
  --pct-font-sans: "Geist", "Inter", system-ui, -apple-system, "Segoe UI", "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", "Noto Sans SC", sans-serif;
  --pct-font-display: "Geist Serif", "Noto Serif SC", "Songti SC", Georgia, serif;
  --pct-font-mono: "Geist Mono", ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  --pct-font-pixel: "Geist Pixel", "Geist Mono", ui-monospace, monospace;
  --pct-fs-xs: 12px; --pct-fs-sm: 13px; --pct-fs-base: 14px; --pct-fs-md: 16px;
  --pct-fs-lg: 20px; --pct-fs-xl: 24px; --pct-fs-2xl: 32px; --pct-fs-3xl: 40px; --pct-fs-display: 56px;
  --pct-glow-accent: 0 0 calc(24px * var(--pct-glow-strength)) var(--pct-accent-glow);
}

/* 派生渐变与降级 */
:root[data-pct-theme] {
  --pct-gradient-aurora: linear-gradient(120deg, #22D3EE 0%, #4F7CFF 32%, #8B5CF6 64%, #F472B6 100%);
  --pct-aurora-blobs: radial-gradient(38% 42% at 22% 28%, rgba(79, 124, 255, .55), transparent 70%),
                      radial-gradient(34% 38% at 78% 22%, rgba(139, 92, 246, .45), transparent 70%),
                      radial-gradient(40% 44% at 62% 78%, rgba(34, 211, 238, .35), transparent 70%),
                      radial-gradient(30% 32% at 18% 82%, rgba(244, 114, 182, .26), transparent 70%);
  --pct-gradient-progress: linear-gradient(90deg, var(--pct-accent-fill), var(--pct-accent-2));
  --pct-gradient-shimmer: linear-gradient(100deg, transparent 20%, var(--pct-shimmer-shine) 50%, transparent 80%);
  --pct-gradient-brand: linear-gradient(135deg, var(--pct-accent-fill), var(--pct-accent-2));
  --pct-gradient-generative: linear-gradient(120deg, var(--pct-accent-fill), var(--pct-accent-2), var(--pct-spectrum-pink));
}
:root[data-pct-motion="0"] { --pct-motion-scale: 0; }
@media (prefers-reduced-motion: reduce) {
  :root[data-pct-theme] { --pct-motion-scale: 0; }
  .pct-ambient, .pct-ambient::before, .pct-ambient::after,
  .pct-skeleton, .pct-glow-border, .pct-status-dot::after,
  .pct-orb, .pct-stream-cursor, .pct-progress-glow::after {
    animation: none !important;
    transition-duration: 1ms !important;
  }
}
:root[data-pct-paused="true"] .pct-ambient,
:root[data-pct-paused="true"] .pct-ambient::before,
:root[data-pct-paused="true"] .pct-ambient::after,
:root[data-pct-paused="true"] .pct-status-dot::after,
:root[data-pct-paused="true"] .pct-progress-glow::after {
  animation-play-state: paused !important;
}
```

> 注：附录 A 为可读参考；生成 `tokens.css` 时把 `--pct-accent-2` 等场景槽位补齐到全部 6 种组合，并按 §6.5 加入 `@supports` 与 `prefers-reduced-transparency` 回退。CSS 降级选择器必须只命中 `.pct-*` 作用域，不得影响三项目既有组件。

---

## 附录 B：术语与依据索引

| 术语 | 含义 |
|---|---|
| 令牌（Token） | 有语义名的设计常量（颜色/尺寸/时长），唯一真源为 `tokens.json` |
| 槽位（Slot） | 随场景变化的语义变量（如 `--pct-accent-fill`），项目皮肤通过槽位注入 |
| 场景（Scene） | OA 办公后台 / 游戏后台 / AI 工作台，对应三套皮肤与默认档位 |
| 皮肤（Skin） | 暗/亮主题 × 场景槽位的具体色值组合 |
| 三层动效 | A 常驻氛围层 / B 交互反馈层 / C 数据动效层（§6.1） |
| 强度档位 | L0 静止 / L1 静谧 / L2 律动 / L3 生成（§6.2） |
| 分区（Zone） | `calm`（上限 L1）/ `expressive`（可单次庆祝）/ `run`（AI 运行态） |
| 暂停 vs 减少动效 | 暂停 = 用户手动冻结 A 层动画、B/C 照常；减少动效 = 系统 `prefers-reduced-motion` 强制 L0 静态最终态；两者独立并存（§6.6） |
| 玻璃两档 | 常规玻璃（顶栏与轻浮层）/ 强玻璃（命令面板、模态、抽屉、Toast、AI 助手面板），均带实色回退；登录表单卡实底（§4.6） |
| FX-01…FX-28 | 本规范特效编号，见 §6.4 索引；FX-28 为禁用项 |
| P0 / P1 / P2 | 必做 / 应当做 / 可选规划，见 §6.4 与 §7.1 |

**依据来源**

- 本团队协作研究报告（docs/design/，t1/t2 产出）：2026 PC 前端高特效设计趋势、玻璃与极光/液态折射/Geist 字体等视觉方向，以及 oa4rust / laiyipao / augmentor 三项目现状审计。
- 三项目源码锚点（见 §8.1–§8.4 逐条文件路径与行号）。
- WCAG 2.2 AA（对比度、焦点可见、目标尺寸、减少动效、透明偏好）。
- 对比度实测：本工作区 `tmp/contrast.mjs`、`tmp/contrast2.mjs` 按 WCAG 2.x 相对亮度公式计算，关键值见 §4.4/§4.6；`theme-init.js` 与公共包落地时建议内置同样的自检脚本。
