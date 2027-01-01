# 五端全构件统一 GLASS 皮肤规范与适配映射（t9）

## 0. 决策快照

- 用户验收 v4 满档 GLASS 示例后要求「彻底的大重构」：五端所有共有构件视觉统一成一个整体，**同一配色下不得出现五套框架默认皮肤**。
- **允许差异**：各子项目保留自己的 accent（场景强调色）与自有布局；**必须一致**：构件的表面材质、边框、圆角、阴影、间距、字阶、状态色、交互反馈、动效、表单与表格实底规则。
- **禁止**向用户暴露 L0–L3、材质档位、降级 UI、`data-pct-tier/material/motion/degrade` 属性；自动兜底只依据 `@supports not`/`prefers-reduced-transparency`，暂停总闸只依据 `data-pct-paused` 与 `prefers-reduced-motion`。
- 零依赖、零 webfont、零外链、0 硬编码色值、canvas ≤1、DPR ≤2、离屏即停；t15 取消体积阈值后仅记录实测体积，不再因体积 fail。

## 1. 五端构件盘点（证据口径）

| 端 | 框架/现有视觉层 | 已用构件 | 位置 |
|---|---|---|---|
| oa4rust/desktop | `o2-design.css`（C9 收敛后无 Naive UI 运行时使用）+ `pct-bridge.css` | `o2-btn/--primary/--ghost/--danger/--sm`、`o2-card`、`o2-table/head/row/wrap`、`o2-drawer-backdrop/panel/close`、`o2-searchbar`、`o2-panel-head`、`o2-pill/--danger/--success`、`o2-list/row/cell`、`o2-kv`、`o2-avatar`、`o2-brand`、`o2-cta` | `oa4rust/frontend/apps/desktop/src/styles/o2-design.css`，44 个 `.vue` |
| oa4rust/mobile | `App.vue` H5 页面令牌 + `pct-bridge.css`（仅 `tokens.h5.css` + 只读反向别名） | `o2-btn`、`o2-cta-btn`、`o2-tabs/o2-tab`、`o2-stat-card`、`o2-status-tag`、`o2-detail-sheet`、`o2-error-banner`、`o2-empty-guide`、`o2-form-field`、`o2-searchbar`、`o2-list-row`、`o2-action-bar`、`ai-skeleton-line` | `oa4rust/mobile/src`，18 个 `.vue` |
| laiyipao/admin | Element Plus + `main.css`（`--el-*` 映射）+ `pct-light.css`（亮色反向别名）+ `ai-*` 组件 | `el-container/aside/header/main`、`el-menu`、`el-button`、`el-card`、`el-table/table-column`、`el-tabs/tab-pane`、`el-dialog`、`el-drawer`、`el-message`、`el-alert`、`el-form/form-item`、`el-input`、`el-input-number`、`el-select/option`、`el-checkbox`、`el-radio-group/button`、`el-switch`、`el-date-picker`、`el-pagination`、`el-progress`、`el-tag`、`el-popconfirm`、`el-empty`、`el-descriptions`、`el-scrollbar`、`AiInsightCard`、`PageSkeleton`、`LoadErrorAlert` | `laiyipao/admin/src`，20 个 `.vue` |
| laiyipao/miniapp | uni-app H5 + `tokens.h5.css` + `ai-*` 组件 | `button`、`input`、`switch`、`tag`、`view`、`SkinBadge`、`LoadErrorCard`、`ai-insight-card`、`ai-cta`、`ai-badge`、`ai-empty` | `laiyipao/miniapp/src`，29 个 `.vue` |
| augmentor/web | AntD 6 `ConfigProvider` + `pctTheme.ts`/`pctThemeContext.ts` + `pct.css`（`.pct-aug-*` 原子包装已消费 `--pct-*`） | `Button`、`Card`、`Table`、`Tabs`、`Menu`、`Modal`、`Drawer`、`message`、`notification`、`Alert`、`Form`、`Input`、`Select`、`Switch`、`Progress`、`Tag`、`Empty`、`Result`、`Spin`、`Statistic`、`Popconfirm`、`Timeline`、`Typography`、`Space`、`Row/Col`、`Layout` | `augmentor/web/src`，92 个 `.tsx` |
| PC 统一主壳 | `packages/pc-shell/shell.css` + 共享包 4 层 | `pct-topbar/topnav/nav-item`、`pct-brand`、`pct-cmd-trigger`、`pct-command`/`command-scrim`/`command-item`/`command-input`/`command-list`、`pct-dock`/`dock-btn`、`pct-shell-card`、`pct-toasts`/`pct-toast`、`pct-frame-dialog`/`frame-toolbar`/`frame-overlay`、`pct-btn`/`pct-icon-btn`、`pct-glass`/`pct-glass-strong`、`pct-grad-text`、`pct-status-dot` | `packages/pc-shell/shell.css` |
| Naive UI（预留映射） | `naive-ui` 依赖仍在 oa4rust frontend，当前无运行时使用 | `n-button`、`n-card`、`n-data-table`、`n-tabs`、`n-modal`、`n-drawer`、`n-message`、`n-menu`、`n-input`、`n-select` | 共享包 `.pct-ui` 皮肤保留对应规则，供未来复用 |

## 2. 统一构件清单与 `.pct-*` 皮肤类

所有公共选择器必须含 `.pct-` 前缀；所有色值/圆角/阴影/字阶/时长/缓动必须来自 `--pct-*` 令牌；所有 keyframes 必须 `pct-` 前缀；统一构件与特效皮肤禁硬编码色值（由 `check-whitelist.mjs` 负向探针守卫）。

### 2.1 布局与导航
- `.pct-topbar`、`.pct-brand`、`.pct-topnav`、`.pct-nav-item`、`.pct-top-actions`（顶栏与导航项）；`.pct-sidebar`、`.pct-menu`、`.pct-menu-item`（侧栏与菜单，`[aria-current="page"]` 激活态）；`.pct-dock`、`.pct-dock-btn`（主壳底部坞）。
- `.pct-tabs`、`.pct-tab`、`.pct-tab-indicator`、`.pct-breadcrumb`、`.pct-breadcrumb-item`、`.pct-page-head`、`.pct-section-head`、`.pct-toolbar`、`.pct-action-bar`。
- 规则：激活态使用 `var(--pct-accent-soft)` 底 + `var(--pct-accent-ink)` 字；悬停态 `var(--pct-surface-hover)` + `var(--pct-border-strong)`；导航项圆角 `var(--pct-radius-sm)`，触控高度 ≥ `var(--pct-control-sm)`。

### 2.2 按钮与表单
- `.pct-btn` 及 `--primary/--soft/--ghost/--danger/--sm/--lg`，`:disabled`、`[data-loading="true"]` spinner；`.pct-icon-btn`。
- `.pct-input`、`.pct-textarea`、`.pct-select`、`.pct-searchbar`、`.pct-date-picker`、`.pct-field`、`.pct-field-label`、`.pct-switch`、`.pct-checkbox`、`.pct-radio`。
- 规则：**表单统一实底** `var(--pct-surface-solid)` + `var(--pct-border-control)`；聚焦边框 `var(--pct-accent-fill)` + `0 0 0 2px var(--pct-accent-soft)`；禁止在输入框上叠加 `backdrop-filter`。

### 2.3 容器与展示
- `.pct-card`（含玻璃渐变面、hover 描边）、`.pct-panel`、`.pct-stat-card`、`.pct-kv`、`.pct-list`、`.pct-list-row`、`.pct-cell`、`.pct-avatar`。
- `.pct-pill`/`.pct-badge`/`.pct-tag`（含 `--success/--danger/--info`）、`.pct-status-dot`、`.pct-rarity`（`--n/--r/--sr/--ssr`）、`.pct-empty`、`.pct-skeleton`、`.pct-spinner`。

### 2.4 数据与表格
- `.pct-table`、`.pct-table-head`、`.pct-table-row`、`.pct-descriptions`、`.pct-pagination`、`.pct-pagination-item`、`.pct-progress`、`.pct-progress-glow`/`.pct-progress-fill`、`.pct-chart-wrap`、`.pct-chart-legend`/`.pct-chart-legend-item`/`.pct-chart-swatch`、`.pct-chart-draw`、`.pct-num-roll`。
- 规则：**表格统一实底** `var(--pct-surface-solid)`；表头 `var(--pct-bg-elevated)`；行分隔与悬停严格用 hairline / surface-hover；禁止毛玻璃背景透出表格行文字。

### 2.5 浮层与反馈
- `.pct-dialog`/`.pct-modal`、`.pct-drawer`、`.pct-command`/`.pct-command-scrim`/`.pct-command-item`、`.pct-toasts`/`.pct-toast`、`.pct-alert`（含 `--success/--danger`）、`.pct-popover`/`.pct-popconfirm`、`.pct-tooltip`、`.pct-result`、`.pct-thinking`/`.pct-thinking-dot`、`.pct-brand-moment`。
- 规则：浮层使用 `var(--pct-bg-elevated)` 或 `var(--pct-surface)` + `var(--pct-shadow-3)`；scrim 使用 `var(--pct-scrim)`；弹窗/抽屉/Toast 各自保持统一圆角 `var(--pct-radius-lg|sm)` 与描边 `var(--pct-border-strong)`。
- 其他补齐全构件：`.pct-tree`/`.pct-tree-node`、`.pct-upload`、`.pct-stream-cursor`、`.pct-grid-veil`、`.pct-orbit`、`.pct-float-gentle`、`.pct-scene-view.is-entering`。

### 2.6 满档 GLASS 特效（同步层 + 按需 FX chunk）

**同步层**（`effects/effects.css`、`effects/pc-glass.css`、`components/pct.css`）：`pct-aurora`（drift）、`pct-atmos`（SVG 噪声）、`pct-grad-text`（渐变流光）、`pct-spotlight`（`--pct-mx/--pct-my`）、`pct-glass`/`pct-glass-strong`、`pct-btn` 基础、`pct-reveal`/`.pct-armed`/`.is-visible`、`pct-status-dot`、`pct-glow-border`（conic `--pct-angle`）、`@property --pct-angle`；场景可选渐进增强旋钮 `var(--pct-aurora-boost,1)` 与 `var(--pct-boost-mult,1)`（带 fallback，不新增基线键）。

**按需 FX chunk**（`fx/pct-fx.css`，由 `fx/loader.js` 空闲注入）：`pct-grid-veil`、`pct-card` 满档材质与 hover、`pct-tilt`（`--pct-rx/--pct-ry` ≤4°）、`pct-btn` 全套变体与 spinner、`pct-glow-border::before`、`pct-progress-glow` + sheen、`pct-status-dot::after` pulse、`pct-skeleton` shimmer、`pct-stream-cursor`、`pct-rarity` glow、`pct-scene-view.is-entering`、`pct-chart-draw`、`pct-orbit`、`pct-float-gentle`、**数字滚动** `.pct-num-roll`/`.is-rolling`、**品牌时刻** `.pct-brand-moment`、**粒子思考态** `.pct-thinking`/`.pct-thinking-dot`（纯 CSS 呼吸，零 canvas），及对应 `pct-*` keyframes。

H5 安全子集：仅 `tokens.h5.css` + 实底/轻渐变/短过渡，禁 `backdrop-filter`、`color-mix`、`@property`、`mask-image`、`clip-path`、`canvas`、淡入错峰；触控目标 ≥44px。

### 2.7 运行时加载与离屏即停

`import { loadPctFx, disposePctFx } from '@shared-pc/theme/fx/loader.js'`：
- 默认 `requestIdleCallback`（超时 1200ms）注入 `fx/pct-fx.css` 与 `fx/pct-ui.css`，`link[data-pct-fx="fx|ui"]` 去重；`loadPctFx({ eager: true })` 可立即注入。
- 仅精细指针（`(hover: hover) and (pointer: fine)`）启用委托式 `pointermove`：`pct-spotlight` 写 `--pct-mx/--pct-my`，`pct-tilt` 写 `--pct-rx/--pct-ry`（限 ±4°），`pointerout` 复位。
- `IntersectionObserver` 对 `.pct-reveal` 加 `pct-armed`→`is-visible` 后立刻 `unobserve`，离屏不持续监听；仅在滚动/尺寸变化时扫描新节点。
- `prefers-reduced-motion: reduce` 与 `:root[data-pct-paused="true"]` 总闸自动停下动效，无档位开关、无降级 UI。

## 3. `.pct-ui` 统一框架皮肤与反向别名

`t9` 在共享包提供 `fx/pct-ui.css`：以 `.pct-ui` 为作用域，先声明框架变量反向别名（右值全部为纯 `var(--pct-*)`），再对 `.el-*`/`.n-*`/`.ant-*`/`.o2-*`/`.ai-*` 与共享 `.pct-*` 做构件皮肤对齐。各端根容器加 `pct-ui` 类即可生效。

- **Element Plus（laiyipao/admin）**：`--el-color-primary`、`--el-bg-color*`、`--el-text-color*`、`--el-border-color*`、`--el-fill-color*`、`--el-mask-color`、`--el-border-radius-base`、`--el-box-shadow*` ← `--pct-*`；皮肤覆盖 `.el-card/.el-dialog/.el-drawer/.el-message/.el-notification/.el-button/.el-tabs/.el-table/.el-input__wrapper/.el-menu/.el-tag/.el-alert/.el-empty/.el-pagination/.el-tree/.el-upload/.el-date-editor/.el-breadcrumb/.el-tooltip__popper`。
- **AntD 6（augmentor/web）**：`antdThemeConfig()` 由 `--pct-*` 生成 ConfigProvider token（已实现），`applyAugmentorPctTokens()` 反向同步；`.pct-ui .ant-*` 补齐卡片/弹窗/抽屉/Toast/按钮/Tabs/表格/表单/菜单/树/上传/日期选择/分页/面包屑/Tooltip 的构件级圆角、阴影、实底与激活态。
- **Naive UI（预留）**：`--n-primary-color/--n-body-color/--n-card-color/--n-text-color/--n-border-color/--n-border-radius` ← `--pct-*`；`.pct-ui .n-*`（button/card/data-table/tabs/modal/drawer/message/menu/input）。
- **o2-* / ai-*（oa4rust 双端、laiyipao ai 组件）**：映射 `.o2-btn`→`.pct-btn`、`.o2-card`→`.pct-card`、`.o2-pill`→`.pct-pill`、`.o2-table*`→`.pct-table*`、`.o2-drawer*`→`.pct-drawer`、`.o2-searchbar`→`.pct-searchbar`、`.o2-tabs`→`.pct-tabs`、`.o2-stat-card`→`.pct-stat-card`、`.o2-status-tag`→`.pct-pill`、`.ai-insight-card`→`.pct-card`、`.ai-skeleton-line`→`.pct-skeleton`。
- **反向别名红线**：业务真源与共享 `--pct-*` 之间只允许「读取/映射」，不允许共享包写 `--el-*`/`--lyp-*`/`--canvas` 等业务变量到业务根节点；`.pct-ui` 作用域内的框架变量别名右值必须为纯 `var(--pct-*)`，由 `check-whitelist.mjs` 精确放行并负向探针校验（含硬编码色值或非 `--pct-*` 右值即失败）。

## 4. 各端适配映射清单与迁移说明（t11–t14 直接照做）

公共步骤（所有端）：
1. 引入共享生成物 `tokens/tokens.css`（H5 为 `tokens.h5.css`）、`effects/pc-glass.css`、`effects/effects.css`、`components/pct.css`；异步按需加载 `fx/pct-fx.css` + `fx/pct-ui.css`（通过 `fx/loader.js` 的 `loadPctFx()`，空闲时注入，不阻塞首屏）。
2. 在应用根 DOM 挂 `pct-ui` 类；保留各端自己的 `data-pct-scene`/`data-pct-theme` 与 `--pct-accent-fill` 场景 accent，不改业务契约与 CSP。
3. 用 `.pct-*` 语义类替换或叠加既有构件皮肤类；表格/表单保持实底，禁止给表格/输入加 `backdrop-filter`。
4. 禁止新增 `data-pct-tier/material/motion/degrade` 与 L0–L3 文案；自动兜底与 `data-pct-paused` 总闸由共享包统一提供。

| 任务 | 端 | 具体映射/迁移 |
|---|---|---|
| t11 | oa4rust/desktop | 保留 `pct-bridge.css` 5 条 `@import` 与 C9 契约边界；在 `o2-design.css` 将 `--color-*`/`--canvas/--surface/--ink/--brand/hairline` 等桥接为 `var(--pct-*)` 只读；把 `.o2-btn/.o2-card/.o2-table*/.o2-drawer*/.o2-pill/.o2-searchbar/.o2-list*/.o2-kv` 一一叠加 `.pct-btn/.pct-card/.pct-table/.pct-drawer/.pct-pill/.pct-searchbar/.pct-list/.pct-kv` 或共用 `.pct-ui .o2-*` 皮肤；根容器加 `pct-ui`；调用 `loadPctFx()`。 |
| t11 | oa4rust/mobile | 严格仅 H5 子集（不引 PC 玻璃/渐变/动画）；`uni-page-body` 只读反向别名保留自有 `--canvas/--surface/--ink/--brand`；把 `.o2-btn/.o2-tabs/.o2-stat-card/.o2-status-tag/.o2-searchbar/.o2-form-field/.ai-skeleton-line` 对齐 `.pct-*` H5 安全类；触控 ≥44px。 |
| t12 | laiyipao/admin | 保留 `index.html` `class="dark"`、CSP meta、`main.css` 真源与 `pct-light.css` 亮色桥接；将 `html.dark` 中 `--el-*` 映射右值改为 `var(--pct-*)`，保留 `--el-fire/ice/...` 品牌语义；根容器加 `pct-ui` 并引入 `fx/pct-ui.css` 覆盖 `.el-*`/`.ai-insight-card`/`.ai-loading`；表格/表单实底；调用 `loadPctFx()`。 |
| t12 | laiyipao/miniapp | 仅 `tokens.h5.css` + `.pct-*` H5 安全构件类；`SkinBadge`/`LoadErrorCard`/`ai-insight-card`/`ai-cta`/`ai-badge`/`ai-empty` 与原生 `button/input/switch/tag` 对齐共享形态；不引入 PC FX/UI chunk。 |
| t13 | augmentor/web | 保留 `main.tsx` 四条同步引入与 `pctTheme.contract.test.ts` 五项断言；`antdThemeConfig()`/`applyAugmentorPctTokens()` 继续作为双向桥；根容器加 `pct-ui`，引入 `fx/pct-ui.css` 对齐 `.ant-*`（Card/Modal/Drawer/message/Button/Tabs/Table/Input/Menu/Progress/Tag/Empty/Alert）；继续收敛 `pct-aug-*` 内联样式到 `--pct-*`；调用 `loadPctFx()`。 |
| t14 | packages/pc-shell | 保留 `index.html` 4 条共享 CSS；`shell.css` 拓扑与 `.pct-*` 类对齐统一构件规范（顶栏/导航/命令面板/卡片/Toast/Dock/FrameDialog/按钮/状态点）；按需 `loadPctFx()` 注入 FX chunk；确认 iframe 主题同步协议与返回主壳逻辑不变。 |

## 5. 自检与验收清单（t10 对照）

- `node packages/shared-pc-theme/scripts/check-all.mjs`：令牌一致性（149 基线键、暗亮对应、6 场景 × 10 槽位、H5 子集、全层 `var(--pct-*)` 引用与 `.pct-ui` 反向别名右值校验）、公共层白名单（含 `.pct-ui` 反向别名专项、硬编码色值禁令）、54 项对比度（正文/次要/三级 ≥4.5:1、控件边界 ≥3:1、6 场景 on-accent ≥4.5:1）、体积实测（仅记录、不设上限）。
- 负向探针（`tmp/pct-negative-probes.mjs` 口径，10/10 应 exit 1）：注入 `data-pct-tier`、裸选择器、非 `--pct-*` 声明、`.pct-ui` 别名硬编码色值/非纯令牌右值、构件/特效硬编码色值、非 `pct-` keyframes、JS 外链/ES2021+ 语法、特效层未定义令牌。
- 运行流畅（INP p75 ≤150ms、CLS ≤0.05、长任务 ≤50ms、每页 canvas ≤1、DPR ≤2、离屏即停、0 webfont/0 外链）：由白名单、对比度与 pc-shell 静态/运行时守卫负责；FX chunk 异步注入，保持首屏不被阻塞。
- 视觉对照：暗/亮 × 五端 × 核心构件（顶栏/侧栏/导航项、按钮、卡片、表格、Tabs、弹窗/抽屉/Toast、命令面板、表单、状态/进度/骨架/空态）逐项截图，同一配色下只允许 accent 与布局差异，不得出现框架默认皮肤。
