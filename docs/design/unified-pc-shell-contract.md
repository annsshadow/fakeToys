# 五端统一 GLASS 主题与统一 PC 主壳架构契约

> 版本：v1.0（用户验收 v4 纯 GLASS 满档示例并选择「统一主壳 + 子应用挂载」后的落地契约） · 日期：2026-12-29 · 作者：shell-architect（AgentTeams / unified-pc-shell-2026 / t1）
> 上游依据：[2026 PC 前端潮流视觉与特效参考](./2026-pc-theme-references.md)、[三项目 PC 前端现状盘点与共享主题接入契约](./shared-pc-theme-audit.md)、[三项目共用 PC 主题规范](./shared-pc-theme-spec.md)、[v3 独立视觉与体验验收评审](./shared-pc-theme-review.md)、[v4 用户验收稿](./preview/README.md)
> 下游消费者：t2 共享主题包、t3 统一主壳、t4 oa4rust、t5 laiyipao、t6 augmentor、t7 集成验收、t8 契约守卫升级
> 规范用语：**必须**（MUST，验收硬门槛）／**应当**（SHOULD，偏离需在 PR 说明理由）／**可以**（MAY，可选增强）
> 本文是 v5 统一主壳阶段的**权威契约**；[shared-pc-theme-spec.md](./shared-pc-theme-spec.md) 中与 v4 验收结论冲突的条款以本文 §15 补丁为准。

---

## 0. 决策快照与三条红线

**用户已验收**：`docs/design/preview/` 的 v4 纯 GLASS 满档示例（固定极光玻璃、满档特效、Dock 仅保留 SCENE / MODE / 暂停；移除 L0–L3 档位、氛围/平面材质切换与降级模拟）。**用户已选择**：「统一主壳 + 子应用挂载」。

**三条红线（所有任务不得越过）**

1. **三项目既有契约红线不改**：不得修改既有品牌令牌值、既有 CSP 策略、既有路由 base、既有 `package.json` 依赖与 lockfile、既有组件状态与键盘/ARIA 逻辑；三项目只允许新增薄适配器与主题同步桥接。
2. **不向用户暴露降级选项**：统一主壳与所有子应用只提供暗/亮、场景归属与「暂停动效」；不提供强度档位、材质切换、降级模拟、检查面板档位开关。底层能力探测与系统偏好（`prefers-reduced-motion: reduce`、`prefers-reduced-transparency: reduce`、`@supports not (backdrop-filter)`）**自动兜底**，且兜底行为对用户透明。
3. **统一的是结构、材质与导航，不是抹平品牌**：`--pct-*` 共享层只做语义/几何/动效与 PC 玻璃表达；品牌语义层（既有 `--lyp-*`／`--el-*`／`--canvas`／`--brand`／`--color-*`／`--ai-*`／AntD `ConfigProvider` token）是只读真源，方向固定为**公共层通过反向别名读取既有层**，不得反向写值。

**一句话架构**：单一 PC 入口主壳 `11.4 落地路线与门禁/` 统一 GLASS 主题、全局导航与命令面板；三个 PC 子应用以同源 iframe 挂载并保留各自 Vite base，主题通过同源 `postMessage` 同步；两端 uni-app H5 只注入共享令牌语义子集与自动兜底，不引入 PC 专属玻璃层；契约测试保留安全/无障碍/性能/品牌语义硬守卫，放宽僵化文件数与类数断言，新增公共层白名单与令牌一致性守卫。

---

## 1. 五端范围矩阵

| 端 ID | 路径与技术栈 | 既有 base / 入口 | 本次挂载方式 | 主题层与场景 | 本次边界 |
|---|---|---|---|---|---|
| `oa-desktop` | `oa4rust/frontend/apps/desktop`（Vue 3 + Vite + Tailwind v4 `@tailwindcss/vite` + `o2-*` 设计系统） | `base: '/oa4rust/'`；`#o2-app-root`；`Content-Security-Policy-Report-Only` 含 `frame-src 'none'` | 同源 iframe 挂载（主壳 `/apps/oa4rust` → `/oa4rust/`） | 共享 `--pct-*` + PC 专属玻璃层 + `adapters/oa4rust/theme.css` 反向别名；`data-pct-scene="oa"` | 不改 `o2-design.css` 令牌值、不改 `AppShell.vue` 命令面板 `role`/键盘逻辑、不改既有主题键 |
| `oa-h5` | `oa4rust/mobile`（uni-app 3 + Vue 3.4.21 + Vite 6.4.6 + wot-design-uni） | `base: '/oa4rust-h5/'`；`App.vue page{}` 令牌 + `src/theme/mobile-components.css`（含 `1rpx`） | 同源子路径入口（默认顶层导航；部署映射独立子路径后可 iframe 挂载） | 共享 `--pct-*` 语义/几何/动效子集 + 品牌语义层别名；**不注入 PC 专属玻璃层**；`data-pct-scene="oa"` | **只覆盖 H5**；不改 App / 微信小程序端、不改 `src/uni.scss` 既有令牌、不改 `pages.json` |
| `lyp-admin` | `laiyipao/admin`（Vue 3 + Vite + Element Plus `unplugin-vue-components` 按需解析） | `base: '/laiyipao-admin/'`；`#app`；`html.dark`；CSP meta `script-src 'self'`（禁止内联脚本） | 同源 iframe 挂载（主壳 `/apps/laiyipao-admin` → `/laiyipao-admin/`） | 共享 `--pct-*` + PC 专属玻璃层 + `adapters/laiyipao/theme.css` 反向别名；`data-pct-scene="game"` | 不改 `--lyp-*`/`--el-*`、不改 `csp_meta.test.ts` 约束、不改 `main.ts` 按需加载 Element Plus、不改 bundle 预算 |
| `lyp-h5` | `laiyipao/miniapp`（uni-app H5 + Vue 3.4.21 + Vite 6.4.4/6.4.6，`build.target: 'es2020'`） | 无显式 `base`（默认 `/`）；`src/styles/tokens.css`（`lyp-tokens-v1`）+ `src/styles/common.css`（1885 行，`@import './tokens.css'`） | 同源子路径入口（默认顶层导航；部署层反向代理到 `/laiyipao-h5/` 后可 iframe 挂载） | 共享 `--pct-*` 语义/几何/动效子集 + 品牌语义层别名；**不注入 PC 专属玻璃层**；`data-pct-scene="game"` | **只覆盖 H5**；不改小程序/App 端、不动 `vite.config.ts` 的 `target: 'es2020'`（BigInt 字面量依赖）、不改 `tokens.css` 版本与文本四阶对比度 |
| `aug-web` | `augmentor/web`（React + Vite + AntD + ECharts） | `base: process.env.VITE_BASE || '/'`；`#root` | 同源 iframe 挂载（主壳 `/apps/augmentor` → `/augmentor/`，由部署注入 `VITE_BASE=/augmentor/`，不改源码） | 共享 `--pct-*` + PC 专属玻璃层 + `adapters/augmentor/theme.ts`；`data-pct-scene="ai"` | 不改 `vite.config.ts` 的 manualChunks、不改 `scripts/check-dist.mjs` 入口 JS 预算、不破既有 a11y 契约 |

**覆盖口径**：五端均纳入共享 `--pct-*` 令牌同步与品牌语义层守卫；PC 专属玻璃层仅 `oa-desktop`、`lyp-admin`、`aug-web` 使用；两端 uni-app 仅 H5 编译产物接入，`App.vue` 的非 H5 条件编译块与原生小程序样式一律不改。

---

## 2. 令牌分层与命名契约

### 2.1 双轴分层（所有权轴 × 生成轴）

为避免与 [shared-pc-theme-spec.md](./shared-pc-theme-spec.md) §3.1 的「L0 原语 / L1 语义 / L2 场景皮肤」生成视角混淆，v5 明确**双轴分层**，所有任务按同一口径实现：

```
所有权轴（谁定义、谁可改、在哪一层生效）
┌──────────────────────────────────────────────────────────────────────┐
│ ① 品牌语义层（只读真源，各端既有文件）                                │
│    oa4rust: o2-design.css 的 --canvas/--surface/--ink/--brand/…        │
│    laiyipao: tokens.css 的 --lyp-*、Element Plus 的 --el-* / --el-fire │
│    augmentor: AntD ConfigProvider token 与既有 colorPrimary             │
│    规则：公共层与适配器不得写入、不得改值、不得删键                     │
├──────────────────────────────────────────────────────────────────────┤
│ ② 共享 --pct-* 语义层（唯一新增令牌真源，五端共用）                    │
│    packages/shared-pc-theme/tokens/tokens.json → tokens.css            │
│    内容：暗/亮语义色、6 组场景皮肤槽位、公共几何/间距/字号/动效/层级     │
│    命名：--pct-* / .pct-* / @keyframes pct-* / data-pct-*              │
│    方向：--pct-x: var(--既有变量) 的反向别名只允许出现在适配器           │
├──────────────────────────────────────────────────────────────────────┤
│ ③ PC 专属玻璃层（仅三 PC 端渲染，五端中 H5 不注入）                    │
│    .pct-glass / .pct-glass-strong / .pct-aurora / .pct-orb / …         │
│    固定满档极光玻璃 + 自动兜底；承载统一主壳与三 PC 子应用的顶栏、浮层   │
└──────────────────────────────────────────────────────────────────────┘
```

**生成轴映射**：`tokens.json` 内仍按 [shared-pc-theme-spec.md](./shared-pc-theme-spec.md) §3.1 的「原语 → 语义 → 场景皮肤」生成 `tokens.css`；品牌语义层是生成时参考的**既有值来源**而非被生成的产物；PC 专属玻璃层消费 ② 的 `--pct-glass-*`、`--pct-aurora-*`、`--pct-shadow-*`、`--pct-gradient-*` 等令牌，不自行定义色值。

### 2.2 共享 `--pct-*` 令牌基线（以 v4 实测稿为准）

- **唯一事实来源**：`packages/shared-pc-theme/tokens/tokens.json`；由脚本生成 `tokens.css`。v4 已经用户验收，`docs/design/preview/tokens.css` 的 **149 个唯一 `--pct-*` 令牌**作为 v5 最小基线，只允许新增（需同步更新规范 §3.4／附录 A 与 t8 令牌一致性守卫），不得删改已验收键名与暗/亮语义色值。
- **结构**：`:root[data-pct-theme="dark"]` 与 `:root[data-pct-theme="light"]` 定义完整语义色（bg/surface/text/border/scrim/focus/状态色/光谱色/玻璃 7 项/阴影 3 项/发光 2 项等）；`:root[data-pct-theme][data-pct-scene="oa"|"game"|"ai"]` 共 6 组只覆写 §3.3 场景槽位白名单；`:root` 放公共几何、控件尺寸、层级、动效时长/缓动、字号与字体栈；`:root[data-pct-theme]` 放派生渐变。
- **兼容修正项（t2 落地时必须处理）**：`docs/design/preview/tokens.css:205` 存在占位符替换痕迹（写成 `--pct-dur-1: 100ms; --pct-dur-fast: var(--pct-dur-1);`），正式包必须规范化为 `--pct-dur-1: 100ms; --pct-dur-fast: var(--pct-dur-1);` 并在生成器中校验所有 `--pct-*` 声明合法。
- **场景槽位白名单**：`--pct-accent-fill`、`--pct-accent-hover`、`--pct-on-accent`、`--pct-accent-ink`、`--pct-accent-soft`、`--pct-accent-glow`、`--pct-accent-2`、`--pct-accent-2-ink`、`--pct-aurora-opacity`、`--pct-glow-strength`（与 [shared-pc-theme-spec.md](./shared-pc-theme-spec.md) §3.3 一致）；OA 靛蓝／GAME 橙／AI 蓝沿用既有品牌语义色。
- **反向别名硬规则**：
  1. 适配器只允许声明 `--pct-*` 与 `.pct-*`，不得定义或覆写 `--lyp-*`、`--el-*`、`--canvas`、`--surface`、`--ink`、`--brand`、`--color-*`、`--ai-*`、AntD token。
  2. 公共 `.pct-*` 组件只消费 ②；现有业务组件只消费 ①；两者通过适配器同值映射共存，不强行拉齐（如 oa4rust `--radius-*`、laiyipao `--lyp-radius: 10px` 与公共 `--pct-radius-md: 12px` 并存）。
  3. laiyipao 五元素色 `--el-fire/ice/lightning/corrosion/kinetic` 及 `-soft/-ink`、`--lyp-glass-*`、`--lyp-motion-*` 被 `designTokens.contract.test.ts` 钉死，只读不改。
  4. 公共包不得出现裸元素选择器、`*`、`!important`（除自动兜底的 `@supports not (backdrop-filter)` / `prefers-reduced-transparency` 与暂停总闸）、未加前缀 keyframes、`.o2-*`／`.el-*`／`.ant-*` 直接覆盖。

### 2.3 PC 专属玻璃层（满档固定表达，仅 PC 三端）

| 项目 | 契约值／规则 |
|---|---|
| 常规玻璃 `.pct-glass` | 暗 `rgba(18,24,36,.68)`／亮 `rgba(255,255,255,.78)`；`--pct-glass-blur: blur(18px) saturate(160%)`；仅用于主壳顶栏、Dock、轻浮层，只允许 primary／secondary 文字 |
| 强玻璃 `.pct-glass-strong` | 暗 `rgba(14,19,30,.86)`／亮 `rgba(255,255,255,.92)`；必须叠在 `--pct-scrim`（暗 `rgba(4,6,10,.72)`）之上；用于命令面板、模态、抽屉、Toast，允许三级文字 |
| 极光氛围 | 满档固定，不设强度档位；`--pct-aurora-opacity`／`--pct-glow-strength` 仅随场景皮肤切换；单 Canvas/单极光层、离屏与隐藏即停 |
| 实底安全区 | 登录卡、数据表格、配置表单、后台列表与移动底栏**保持实底**，禁止在其上叠玻璃；表单/审批区可标 `data-pct-zone="calm"` 仅约束动效，不改变材质 |
| 自动兜底 | `@supports not ((backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px)))` 或 `@media (prefers-reduced-transparency: reduce)` 时，`.pct-glass`／`.pct-glass-strong` 自动切到 `--pct-glass-solid-fallback`（暗 `#161B27`／亮 `#FFFFFF`）并关 `backdrop-filter`；`prefers-reduced-motion: reduce` 时 A 层动效自动静止且仅动 `transform`/`opacity` 的预算保持 |
| 用户可见控制 | **仅**暗/亮主题、场景归属（主壳导航切换）、「暂停动效」按钮（`aria-pressed`，只冻结 A 层氛围动画，B/C 反馈照常）；严禁 `data-pct-material`／`data-pct-tier`／`data-pct-motion` 的选择 UI 与降级模拟按钮 |

### 2.4 跨端通用硬底线

- 对比度：正文/次要/三级文字暗 `15.89/9.48/5.83:1`、亮 `17.76/7.94/5.44:1`，均 ≥4.5:1；控件边界用 `--pct-border-control`（暗 `#64748B`／亮 `#7C8491`，≥3:1）；发丝线只做装饰。
- 性能与运行流畅（2026-12-29 用户决策 m00833：**取消体积预算，只看运行流畅**）：不再以 gzip/KB 上限判失败，各体积脚本仅记录实测值；硬底线改为零 webfont、零外链、零新增运行时依赖；每页持续动画 canvas ≤1、DPR ≤2、离屏/隐藏/暂停/reduce-motion 即停、INP p75 ≤150ms、CLS ≤0.05、长任务 ≤50ms，且超阈值自动停掉氛围动画（不出现任何用户可见档位/降级 UI）。
- 无障碍：WCAG 2.2 AA；焦点环、skip link、命令面板 `role="dialog"`/焦点归还、`aria-pressed`/`aria-expanded`/`aria-selected` 全部保留；流式文本不逐 token 播报；图表必须配文字摘要。

---

## 3. 统一 PC 主壳架构

### 3.1 同源部署与路由表

主壳与五端必须部署在**同一 origin** `11.4 落地路线与门禁`，以同源保证 `postMessage` 的 `origin` 校验、共享 `localStorage["pct-theme"]` 与静态资源同站缓存。各子应用**保持既有 Vite base 不变**（augmentor 仅由部署环境注入 `VITE_BASE=/augmentor/`）。

| 主壳路由（History API） | 目标子应用 | iframe `src` / 导航目标 | 挂载方式 | 说明 |
|---|---|---|---|---|
| `/` | 主壳工作台 | — | 主壳自身 | 统一顶栏、侧栏/导航、命令面板、五端入口、主题状态 |
| `/apps/oa4rust` | `oa-desktop` | `/oa4rust/` | 同源 iframe | 主壳 URL 稳定，刷新后仍回到主壳框架 |
| `/apps/laiyipao-admin` | `lyp-admin` | `/laiyipao-admin/` | 同源 iframe | 同上 |
| `/apps/augmentor` | `aug-web` | `/augmentor/` | 同源 iframe | 部署注入 `VITE_BASE=/augmentor/` |
| `/apps/oa4rust-h5` | `oa-h5` | `/oa4rust-h5/` | 默认顶层同源导航；部署映射到独立子路径后可升级为 iframe | H5 视口适配与 uni-app 路由由自身接管 |
| `/apps/laiyipao-h5` | `lyp-h5` | 既有 H5 入口（部署层可代理到 `/laiyipao-h5/`） | 默认顶层同源导航；代理后可升级为 iframe | 不改 `laiyipao/miniapp/vite.config.ts`，避免破坏 `target: 'es2020'` 与既有 H5 base |

**深链约定**：主壳可通过 `/apps/<id>?path=<子应用内部路由>` 传递初始路由；iframe 挂载时由主壳在 `pct:theme-sync` 握手中附 `initialPath`，薄适配器调用各端既有 router `replace`（不新增路由模式）；顶层导航时通过查询参数传递，由薄适配器消费一次后清理。

### 3.2 为什么选择同源 iframe + postMessage

1. **运行时与样式强隔离**：三 PC 子应用分别是 Vue 3 + Tailwind v4 + `o2-*`、Vue 3 + Element Plus + `--el-*`、React + AntD 6；同源 iframe 避免三套全局 CSS、样式重置、Monkey-patch、Vue/React runtime 与 `window` 污染，符合「三项目仅加薄适配器」的约束。
2. **既有 base 与 CSP 红线不动**：iframe `src` 直接指向各端现有产物路径，不要求改 Vite `base`、不改路由模式、不改 `laiyipao/admin` 的 CSP meta `script-src 'self'`。
3. **同源消息可严格校验**：`event.origin === window.location.origin` 且校验 `event.source` 为直接父/子窗口，避免跨域注入；同源 `localStorage["pct-theme"]` 可作为初始态与断链恢复的共享兜底。
4. **降级路径独立**：任一子应用构建失败或白屏时，主壳仍能正常工作并提示该子应用不可用，不影响其他端与命令面板。

**禁止事项**：主壳**不得**直接读写 iframe 内 DOM、Vue/React 实例、`o2-*` 状态或业务 store；同源仅用于 `postMessage` 与 `load` 事件检测。子应用**不得**因嵌入主壳而关闭自身独立运行能力（直接访问 `/oa4rust/` 等必须完整可用）。

**部署层响应头要求（不写入前端源码）**

- 三 PC 子应用同源响应头必须允许同源嵌入：`Content-Security-Policy: frame-ancestors 'self'`（或等价放宽到同源），并**不得**下发 `X-Frame-Options: DENY`／`SAMEORIGIN` 之外的阻断；`laiyipao/admin` CSP meta 中的 `frame-ancestors` 禁令保持不变，由 HTTP 响应头统一处理。
- `oa4rust` 开发态 `Content-Security-Policy-Report-Only` 中的 `frame-src 'none'` 只约束该子应用内部再嵌 iframe，不阻止主壳嵌入它；若子应用自身需嵌入内容，由部署策略另行评估，不在本次范围。
- 主壳自身响应头 `script-src 'self'` 与五端一致，不引入内联脚本与 CDN。

### 3.3 同源 `postMessage` 主题同步协议（v1）

**权威状态**：主壳持有 `localStorage["pct-theme"]`（格式沿用 [shared-pc-theme-spec.md](./shared-pc-theme-spec.md) §3.2，v5 精简为 `{ "theme": "dark|light", "scene": "oa|game|ai", "paused": false }`；**不再写入** `motion`/`material` 切换字段，由公共层固定满档 + 系统自动兜底）。子应用既有持久化键完全不动（oa4rust 既有主题键、laiyipao `html.dark`、augmentor 无既有主题键）。

**通用信封**

```ts
interface PctMessage<T = unknown> {
  protocol: 'pct-shell';
  version: 1;
  type: 'pct:ready' | 'pct:theme-sync' | 'pct:theme-state' | 'pct:navigate' | 'pct:command';
  id: string;                 // 请求-响应配对；响应回传同一 id
  payload: T;
}
```

**发送与校验（必须）**

1. 仅接受 `event.origin === window.location.origin`；iframe 内薄适配器还须校验 `event.source === window.parent`，主壳须校验 `event.source === iframe.contentWindow`。
2. 校验 `data.protocol === 'pct-shell'`、`data.version === 1`、`typeof data.id === 'string'`；不匹配直接丢弃，不抛错、不回显。
3. 消息幂等：同一 `(type, payload)` 重复投递不产生副作用；主题应用只写根属性与 `meta[name="theme-color"]`，不触发 view transition 抖动。
4. 握手：iframe `load` 后主壳发 `pct:theme-sync`，子应用薄适配器回 `pct:ready` + `pct:theme-state`；子应用先读同源 `localStorage["pct-theme"]` 或自身默认，避免首帧闪烁（laiyipao CSP `script-src 'self'` 禁内联脚本，在 `main.ts` 最早处同步执行，接受至多一帧过渡）。

**消息定义**

| `type` | 方向 | payload | 语义 |
|---|---|---|---|
| `pct:theme-sync` | 主壳 → 子应用 | `{ theme: 'dark'|'light', scene: 'oa'|'game'|'ai'|'inherit', paused: boolean, initialPath?: string }` | 主壳权威主题下推；`scene='inherit'` 表示子应用使用自身归属场景（oa-desktop=oa、lyp-admin=game、aug-web=ai） |
| `pct:theme-state` | 子应用 → 主壳 | `{ theme, scene, paused, appId }` | 子应用确认已应用根属性；用于主壳诊断与集成验收 |
| `pct:ready` | 子应用 → 主壳 | `{ appId, version: 1 }` | 子应用薄适配器初始化完成，可接收主题与命令 |
| `pct:navigate` | 主壳 → 子应用 | `{ path: string }` | 命令面板选中子应用内条目后下推路由，由适配器调用既有 router |
| `pct:command` | 子应用 → 主壳 | `{ action: 'open-command' | 'toggle-pause' | 'set-theme' | 'switch-app', value?: string }` | 子应用顶栏/快捷键请求主壳统一能力；仅在嵌入态发送，独立运行时走自身既有逻辑 |

**根属性同步集合（必须）**

- 三 PC 子应用薄适配器在 `<html>` 设置 `data-pct-theme` 与 `data-pct-paused`；`data-pct-scene` 固定为各自归属场景（oa/game/ai），不随主壳当前浏览的场景皮肤改变，避免品牌语义串台。
- oa4rust 同步维护既有 `data-theme`（与 `data-pct-theme` 同值），不改 `createThemeProvider` 语义；laiyipao 保留 `html.dark` 与 `--el-*` 既有值，仅在 `data-pct-theme="light"` 时由适配器按既有令牌映射追加 `--pct-*`（不改既有 `html.dark` 与既有变量值）；augmentor 由 `theme.ts` 把 `ConfigProvider` token 同步到 `--pct-*`。
- **不通过消息同步** `data-pct-motion`、`data-pct-material`、`data-pct-tier`、`data-pct-degrade`；这些属性由公共层固定满档与 `@supports`／媒体查询自动兜底决定，UI 不暴露。

### 3.4 统一导航与命令面板

- **统一导航**：主壳顶栏提供「工作台 / OA 工作台 / 游戏后台 / AI 编辑台 / H5 入口」与暗/亮、暂停控制；导航切换只更新主壳路由与 iframe `src`（或同源 H5 顶层跳转），不销毁其他子应用的 `localStorage` 持久化。
- **命令面板**：由主壳统一提供，沿用 [shared-pc-theme-spec.md](./shared-pc-theme-spec.md) §7.8 的 `.pct-command` 结构、分组筛选、上下键、Esc 焦点归还与 `role="dialog"`；快捷键 `Ctrl/⌘ + K`。命令源包括五端入口、主题切换、暂停动效与子应用上报的命令（经 `pct:command`）。
- **子应用既有命令面板不删除**：oa4rust `AppShell.vue` 的 `role="dialog"` 与 `data-oa-command-search`、laiyipao `AdminLayout.commandPalette*` 契约全部保留；嵌入态下可由薄适配器把 `Ctrl/⌘ + K` 转发给主壳（`pct:command`），独立运行态维持原行为。

### 3.5 主壳验收门禁（t3 / t7）

- 同源五端可用、单端失败不拖垮主壳；刷新 `/apps/<id>` 保持在主壳框架内。
- 主题切换 1 次消息内全端生效，`aria-pressed` 同步；origin 校验拒绝跨源伪造消息。
- 主壳与子应用都没有强度／材质／降级选项 UI；`prefers-reduced-motion: reduce` 与 `@supports not (backdrop-filter)` 自动兜底实测生效。
- 无内联脚本注入、无外链字体/CDN、无公共层运行时依赖；命令面板键盘与焦点归还测试通过。

---

## 4. uni-app H5 端 CSS 兼容边界

### 4.1 注入范围与隔离

| 允许的公共层内容 | 禁止的内容 |
|---|---|
| `tokens.css` 中的 `--pct-*` 语义/几何/动效令牌子集（暗/亮 + 对应场景槽位），以 `@import` 或构建注入方式置于既有 `tokens.css` 之后 | PC 专属玻璃层 `.pct-glass`／`.pct-glass-strong`／`.pct-aurora` 的富效果规则、主壳 `layout.css` 基线、`html, body` 全局重置 |
| 品牌语义层 → `--pct-*` 的**只读反向别名**（薄适配器，仅 `--pct-*` 与 `.pct-*`） | 在公共层写 `rpx` 单位、写 `.o2-*`／`.el-*`／`.ant-*`／`wot-*` 覆盖、新增 `--lyp-*`／既有令牌值 |
| 底层自动兜底规则（`@supports`、`prefers-reduced-transparency`、`prefers-reduced-motion`） | 面向用户的降级选项、检查面板、档位/材质切换、Canvas/WebGL/three.js |

两端既有令牌真源保持不动：`oa4rust/mobile` 消费 `App.vue page{}` 与 `src/theme/mobile-components.css`（含 `1rpx`）；`laiyipao/miniapp` 保持 `src/styles/tokens.css`（`lyp-tokens-v1`）与 `common.css` 的 `@import`、`:focus-visible` `3rpx`/`2rpx` 偏移、`prefers-reduced-motion` 兜底 `animation-duration: 0.01ms !important`。

### 4.2 CSS 特性兼容表（H5 编译产物）

| 特性 | H5 处理 | 兜底／边界 |
|---|---|---|
| `rpx` | uni-app 编译期自动换算；**公共包不得写 `rpx`**，公共几何令牌用 `px` | 业务既有 `1rpx`/`3rpx` 保持不动，由 uni-app 底层换算 |
| `backdrop-filter` | 仅在 H5 自动兜底可用的环境使用轻玻璃，禁止强玻璃叠层与大面积模糊 | `@supports not ((backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px)))` 与 `prefers-reduced-transparency: reduce` 自动切 `--pct-glass-solid-fallback` 并 `backdrop-filter: none` |
| `color-mix()` / `@property` / `view-transition` / `mask-image` / `clip-path` | H5 不依赖这些特性表达核心布局与可读性 | 缺失时按 `@supports` 自动回退到实色与静态最终态，**不向用户暴露降级选项** |
| `prefers-reduced-motion: reduce` | 系统只读信号，自动关闭 A 层氛围动效并静态化 | 保留 `laiyipao/miniapp/src/styles/common.css` 既有 0.01ms 兜底；`oa4rust/mobile` 既有 reduce 规则不删 |
| `es2020` / `BigInt` 字面量 | `laiyipao/miniapp/vite.config.ts` 钉死 `build.target: 'es2020'` / `esbuild.target: 'es2020'` | 公共包脚本（若有）必须兼容 es2020，不引入 BigInt 之外的更高语法 |

### 4.3 H5 主题同步

- H5 薄适配器读取同源 `localStorage["pct-theme"]` 决定 `data-pct-theme` 与 `data-pct-paused`（`data-pct-scene` 固定为 oa/game）；若以顶层同源导航打开，主题通过同 origin 存储天然一致，无需 postMessage。
- 若部署层将两端 H5 映射到独立子路径并使用 iframe 挂载，则复用 §3.3 同一 `pct-shell` v1 协议（子应用回 `pct:ready` / `pct:theme-state`），且 H5 薄适配器**只应用主题属性与 `--pct-*` 令牌**，不应用 PC 专属玻璃层规则。
- H5 薄适配器在页面提供「返回主壳」入口（同源跳转 `/`），不改动既有 uni-app 页面栈与 `pages.json`。

---

## 5. 三项目契约测试升级原则与清单（t8）

### 5.1 五条升级原则

1. **只放宽僵化断言，不删守卫**：每条被修改的断言必须记录「原断言 → 新等价守卫 → 放宽理由」，PR 说明中逐条列出。
2. **五类硬守卫原样保留**：CSP、对比度、a11y（焦点/ARIA/skip link/点击目标）、运行流畅（体积预算按 m00833 取消，改由 INP/CLS/长任务/canvas/DPR/离屏即停/零 webfont 与零外链守卫承担）、品牌语义（既有令牌值与版本），一条不得删、不得调低阈值。
3. **公共层与业务层分账**：公共层新增样式与令牌由**包级白名单守卫 + 令牌一致性守卫**验收；业务层既有文件数与类数断言改为「白名单 + 下限/相对增量」，避免把共享层文件误算进业务回归。
4. **测试与适配器同 PR**：任何新增 `--pct-*`／`.pct-*` 或薄适配器文件，必须在同一 PR 更新白名单与一致性基线；禁止先合并代码后补测试。
5. **全绿口径**：三项目既有测试命令、统一主壳测试与 t8 新增守卫在 CI 全绿；`--only rust-lints,llm-lab,augmentor-web` 的既有过滤范围不改。

### 5.2 保留清单（硬守卫，原样不动）

| 守卫类别 | 具体测试／脚本（路径） | 保留内容 |
|---|---|---|
| CSP | `laiyipao/admin/tests/csp_meta.test.ts` | `script-src 'self'` 无 `unsafe-*`；`style-src` 带 `'unsafe-inline'`；meta 不得含 `frame-ancestors`；注释须提 `X-Frame-Options`；HTTP 响应头由部署层放行同源 `frame-ancestors` |
| 对比度／令牌版本 | `laiyipao/admin/tests/designTokens.contract.test.ts`、`laiyipao/miniapp/src/styles/tokens.contract.test.ts`、`oa4rust/frontend/apps/desktop/src/contracts/designTokens.ratchet.contract.test.ts`、`oa4rust/frontend/apps/desktop/src/views/R490*/R501*/R508*`、`oa4rust/frontend/apps/desktop/src/contracts/R525.desktopVisualRhythm.contract.test.ts` | `lyp-tokens-v1`；文本四阶对四表面 ≥4.5:1 且亮度递减；`*-ink` 对 18% soft 与 panel-3 ≥4.5:1；`--pct-*` 文本对比度 ≥4.5:1；ratchet 白名单只降不升、`PX_MAX` 不提高 |
| a11y | `oa4rust/frontend/tests/a11y/pages.a11y.test.ts`（axe-core jsdom + `a11y-exemptions.json`）、`oa4rust/frontend/apps/desktop/src/contracts/utils/reducedMotion.contract.test.ts`、`utils/skipLink.contract.test.ts`、`oa4rust/frontend/packages/ui/src/components/AppShell.layoutTokens.contract.test.ts`、`laiyipao/admin/tests/textContrast.test.ts`、`focusVisible.contract.test.ts`、`skipLink.test.ts`、`a11y.clickTargets.test.ts`、`laiyipao/miniapp/src/styles/tokens.contract.test.ts`（3rpx/2rpx 焦点环、reduce 0.01ms）、`augmentor/web/src/pages/` 下 R503/R578/R580/R582/T547/T553/T569/T658 契约 | 焦点环、skip link、ARIA、点击目标、命令面板焦点归还、`prefers-reduced-motion` 兜底全部原样保留 |
| 运行流畅与结构性不变量 | `laiyipao/admin/tests/bundle_size.test.ts`（main.ts 不得 `app.use(ElementPlus)`／`import element-plus/dist/index.css`；vite.config 不得 `manualChunks: element-plus`；size-report.mjs 仅记录实测）、`augmentor/web/scripts/check-dist.mjs`（入口 JS 恰好 1 份、11 页面 chunk 齐全、首屏 modulepreload 无 echarts、antd-icons-vendor 独立 chunk、产物引用完整、无未替换占位符；体积仅记录）、`packages/shared-pc-theme/scripts/check-budget.mjs`（仅记录各端 gzip 实测）、`packages/pc-shell/scripts/check-shell.mjs`（22 项：单 Canvas/DPR≤2/离屏即停/PerformanceObserver 流畅阈值/零 webfont 零外链等）、`augmentor/web/scripts/check-warnings.mjs`、`laiyipao/miniapp/src/test/toolchain_pin.test.ts`、`laiyipao/miniapp/src/styles/visual_structure.contract.test.ts` 等 | 禁用项与结构性不变量不放开；体积上限已按 m00833 取消，运行流畅阈值（INP p75 ≤150ms、CLS ≤0.05、长任务 ≤50ms、canvas ≤1、DPR ≤2、离屏即停、0 webfont/0 外链）原样保留 |
| 品牌语义与视觉结构 | `laiyipao/admin/tests/hardcodedColors.contract.test.ts`（`<style>` 内不得硬编码色值）、`laiyipao/admin/tests/DashboardView.chartTokens.test.ts`、`R3SixComponents`/`R4FourViews`/`R5FourViews`/`R588`/`R590`、`AdminLayout.commandPalette*.test.ts`、`laiyipao/miniapp/src/styles/visual_system.contract.test.ts`（`--lyp-visual-version: lyp-visual-v1`、≥19 页 `page-root`）、`oa4rust/frontend/apps/desktop/src/contracts/C9.designSystemConvergence.contract.test.ts` 中 `@import "tailwindcss"`／`@theme` 九色／`--ai-grid-unit`／插件与 `#o2-app-root` 断言、`colorScheme.contract.test.ts` | 品牌真源与版本标记、既有组件语义与命令面板交互契约不动 |
| 端到端 | `oa4rust/frontend/e2e-mocked`（`shell-reflow`、`shell-drawer-keyboard`、`pages.usability`） | 既有用例不改断言口径 |

### 5.3 放宽清单（僵化文件数与类数断言，精确替换口径）

| 文件与位置 | 原僵化断言 | 升级后的等价断言 | 放宽理由 |
|---|---|---|---|
| `oa4rust/frontend/apps/desktop/src/contracts/C9.designSystemConvergence.contract.test.ts:86` | `expect(readdirSync(resolve(APP, 'styles'))).toEqual(['o2-design.css'])` | 改为白名单集合断言：允许 `o2-design.css` + 明确的主题桥接文件（如 `pct-bridge.css`，文件名由 t4 与 t8 共同登记），且桥接文件只能 `@import` 公共包与定义 `--pct-*`／`.pct-*`，不得重定义既有令牌 | 单一文件数断言会直接拒绝任何薄适配器落地 |
| 同文件 `:91` | `expect(hits.length).toBeGreaterThanOrEqual(555)`（`o2-*` 类引用数） | 保留 ≥555 下限，但统计时排除 `.pct-*` 与白名单适配器文件；另加一条「公共层 `.pct-*` 引用存在且仅出现在桥接/授权文件」守卫 | 避免新增公共类与旧类计数互相干扰，同时不降低 `o2-*` 既有覆盖率 |
| `oa4rust/frontend/apps/desktop/src/contracts/designTokens.ratchet.contract.test.ts` | 扫描 `desktop/src` 下除 `o2-design.css` 外所有 `.vue/.css`，`ALLOWED` HEX 白名单与逐文件 `PX_MAX` 上限（未列出文件为 0） | 扫描时排除「公共层白名单文件」（由 t8 定义的清单），公共层色值与尺寸由 §5.4 包级守卫验收；`ALLOWED` 与 `PX_MAX` 数值不提高 | 公共包令牌不能逐文件塞进 ratchet 白名单；业务文件硬编码闸门保持 |
| `laiyipao/admin/tests/hardcodedColors.contract.test.ts` | `src/**/*.vue` 的 `<style>` 段不得出现 `#hex`/`rgb()`/`hsl()` 字面量（剥离注释与 `var` 兜底后） | 规则原样保留，但允许 Vue 文件中只通过 `@import`/类引用消费公共层样式；新增例外仅限公共层白名单文件，且颜色字面量只允许存在于 `packages/shared-pc-theme/tokens/` 与既有 `admin/tokens.css` | 适配器不得在 Vue `<style>` 写色值，但必须允许引用公共层 |
| `laiyipao/admin/tests/bundle_size.test.ts` / `size-report.mjs` | raw ≤220KB / gzip ≤80KB 按构建产物全量计 | m00833 取消体积预算，改为只记录实测；保留前 6 条结构性按需 ElementPlus 守卫，新增断言确认体积不再成为失败条件 | 用户明确「取消体积预算，只看运行流畅」 |
| `augmentor/web/scripts/check-dist.mjs` | 入口 JS 恰好 1 份 ≤50KB、11 页面 chunk 各 ≤100KB，vendor 体积基线 | 取消入口 50KB / 页面 100KB / vendor 基线体积上限，仅记录实测；入口 1 份、11 页 chunk、首屏无 echarts、icons 独立 chunk、产物引用与占位符守卫全部保留 | 同上；只放宽体积类上限，不动结构契约 |
| `packages/shared-pc-theme/scripts/check-budget.mjs`、`laiyipao/admin/tests/pctTheme.contract.test.ts`、`laiyipao/miniapp/src/theme/pctH5.contract.test.ts`、`laiyipao/miniapp/scripts/size-report.mjs` | 公共层每端 ≤8KB gzip、单适配器 ≤1.5KB、H5 产物 ≤1260KB | 改为仅记录实测 gzip/产物体积；保留无硬编码色、无 PC 玻璃层、CSP、ES2020 等兼容/品牌断言 | 同上 |
| `laiyipao/miniapp/src/styles/visual_system.contract.test.ts` | `pageFiles.length >= 19`、`page-root`、无 scoped `.card` 覆盖 | 保持 ≥19 与 `page-root` 不变；仅当页面集合经 `pages.json` 合法变化时按清单更新，不因公共层 `@import` 放宽视觉结构 | 公共层不改变页面结构 |
| `oa4rust/frontend/e2e-mocked` / `pages.a11y.test.ts` | 既有页面清单与例外表 | 不改断言；若主壳嵌入态产生新页面/路由，以新增用例覆盖而非修改旧用例 | 保留既有端到端语义 |

### 5.4 新增守卫清单（t8 实现）

1. **公共层白名单守卫**（三项目 + 主壳各一份或共享工具）：
   - 文件白名单：只允许 `packages/shared-pc-theme/**` 与登记的薄适配器路径引入公共层；新增文件必须先登记。
   - 命名空间白名单：公共层 CSS 自定义属性必须 `--pct-*`，类名必须 `.pct-*`，keyframes 必须 `pct-*`，根/分区属性必须 `data-pct-*`；禁止裸元素、`*`、未加前缀 `@keyframes`、`.o2-*`／`.el-*`／`.ant-*` 直接覆盖；`!important` 仅限 §2.3 自动兜底与暂停总闸。
   - 品牌语义只读守卫：适配器不得出现 `--lyp-*`／`--el-*`／`--canvas`／`--brand`／`--color-*`／`--ai-*` 的**定义**（`var(--既有变量)` 读取允许）。
2. **令牌一致性守卫**：
   - `tokens.json` ↔ `tokens.css` 同名同值；暗/亮语义键一一对应；场景槽位只允许 §2.2 白名单键；149 个已验收 `--pct-*` 键不得删除或改名；新增键需更新基线。
   - 五端桥接一致性：三 PC 端与两端 H5 注入的 `--pct-*` 子集均来自生成物，无业务侧私自新增 `--pct-*` 字面量。
   - 对比度守卫：对生成的暗/亮文字与玻璃组合复算 WCAG ≥4.5:1（复用既有算法，不引入新依赖）。
   - `preview/tokens.css:205` 占位符规范化已在 §2.2 登记，正式包必须通过合法性检查。
3. **统一主壳协议守卫**：
   - `origin` 严格等于 `location.origin`、校验 `event.source`、`protocol: 'pct-shell'`、`version: 1`、消息幂等、握手超时与独立运行态回退。
   - **无降级选项 UI 守卫**：主壳与五端源码/文案中不得出现面向用户的强度档位、材质切换、降级模拟、`data-pct-tier`/`data-pct-material` 选择控件或检查面板档位开关；仅允许 `aria-pressed` 的暂停按钮与暗/亮切换。
4. **uni-app H5 兼容守卫**：
   - 公共包与薄适配器源码中不得出现 `rpx`、`.pct-glass` 强玻璃规则、Canvas/WebGL/three.js 依赖。
   - 两端 H5 的 `App`/小程序端文件零改动（以 git diff 路径白名单校验）；`laiyipao/miniapp/vite.config.ts` 的 `target: 'es2020'` 与 `toolchain_pin.test.ts` 原样通过。
   - 自动兜底规则存在性守卫：`@supports not (backdrop-filter...)`、`prefers-reduced-transparency: reduce`、`prefers-reduced-motion: reduce` 均存在且无对应 UI 开关。
5. **t8 验收口径**：上述守卫在 `oa4rust/frontend`、`laiyipao/admin`、`laiyipao/miniapp`、`augmentor/web` 与统一主壳五处运行均绿，且 §5.2 保留清单无一条被删除或降阈值（体积类上限依 m00833 由 t15 明确取消，见 §5.5）。
6. **运行流畅守卫（t15 / m00833）**：
   - `packages/pc-shell/core.mjs` 导出 `FLUIDITY_LIMITS`（`INP_P75_MS: 150`、`CLS: 0.05`、`LONG_TASK_MS: 50`、`MAX_CANVAS: 1`、`MAX_DPR: 2`、`MAX_WEBFONTS: 0`、`MAX_EXTERNAL_RESOURCES: 0`）与 `percentile75` / `summarizeFluidity` 纯函数，供单测与运行时共用。
   - `packages/pc-shell/shell.js` 用 `IntersectionObserver` 监测单 Canvas 离屏即停，用 `PerformanceObserver`（`longtask` / `layout-shift` / `event`）采样并按 `summarizeFluidity` 汇总；任一超阈值即自动停掉氛围动效并将结果写入 `window.__PCT_FLUIDITY__`，不新增用户可见档位或降级 UI。
   - `packages/pc-shell/scripts/check-shell.mjs` 22 项静态门禁校验上述守卫与零 webfont/零外链；体积脚本与测试仅记录实测，不因体积退出 1。

### 5.5 体积预算取消决策（m00833，t15）

用户明确决策「取消体积预算，只看运行流畅」。据此取消公共层每端 8KB gzip、单适配器 1.5KB、laiyipao/admin 220/80KB、laiyipao/miniapp 1260KB、augmentor 入口 50KB / 页面 100KB / vendor 基线等所有**体积类上限断言**，改为记录实测体积；任何体积增长都不再触发失败。CSP、对比度、a11y、品牌语义、白名单、按需加载结构与 §5.4 运行流畅阈值全部保留，负向探针仍须拦截非体积类违规。

---

## 6. 任务分工与交付边界（t2–t8）

| 任务 | 负责端／产物 | 必须遵守本契约 | 不得越界 |
|---|---|---|---|
| t2 | `packages/shared-pc-theme/`（tokens.json/css、effects.css、pc-glass.css、components/pct.css、adapters/*、theme-init.js） | §2 全节、§4.2 兼容表、§5.4 令牌一致性 | 不改三项目任何源码、不引入运行时依赖 |
| t3 | 统一主壳（路由、导航、命令面板、同源 iframe 容器、postMessage 总线、主题权威） | §3 全节、§2.3、§5.4 协议守卫 | 不直接操作子应用 DOM/store、不加降级 UI |
| t4 | `oa4rust/frontend/apps/desktop` + `oa4rust/mobile`（H5）薄适配器 | §2.1/2.2、§3.3、§4、§5.3 oa4rust 放宽 | 不改 `o2-design.css` 令牌值、不改 mobile 非 H5 端、不改 CSP |
| t5 | `laiyipao/admin` + `laiyipao/miniapp`（H5）薄适配器 | §2.1/2.2、§3.3、§4、§5.3 laiyipao 放宽 | 不改 `--lyp-*`/`--el-*`、不改 `csp_meta` 与 ElementPlus 按需加载、不改小程序/App 端 |
| t6 | `augmentor/web` 薄适配器 | §2.1/2.2、§3.3、§5.3 augmentor 放宽 | 不改 `vite.config.ts` manualChunks 与 `check-dist.mjs` 结构性不变量 |
| t7 | 五端集成验收、同源主题同步与视觉回归 | §3.5、§5.2 保留清单 | 不把降级 UI 或档位切换当作通过条件 |
| t8 | §5.3 放宽 + §5.4 新增守卫 | §5 全节 | 不删硬守卫；体积预算按 §5.5 由 t15 取消 |
| t15 | 取消体积预算并保留运行流畅守卫 | §2.4、§5.2/§5.4、§5.5 | 只放宽体积类上限与同步文档；不动 CSP/对比度/a11y/白名单与运行流畅阈值 |

---

## 7. 部署前置条件与开放问题

| 编号 | 问题／前置条件 | 默认建议（不阻塞 t1–t6 开工） | 决策人 |
|---|---|---|---|
| Q1 | 主壳与五端的同源域名与路径前缀 | 统一 `11.4 落地路线与门禁`；PC 三端保持 `/oa4rust/`、`/laiyipao-admin/`、`/augmentor/`（`VITE_BASE` 注入）；H5 走 `/oa4rust-h5/` 与代理后的 `/laiyipao-h5/` | captain／部署 |
| Q2 | `laiyipao/admin` 同源 iframe 嵌入响应头 | **已定（2026-12-29，队长拍板）：采用同源 iframe 挂载，部署层下发 `Content-Security-Policy: frame-ancestors 'self'`，并撤下 `X-Frame-Options: DENY`；不改仓库 `index.html` 的 CSP meta，也不改 `tests/csp_meta.test.ts`。** 仅允许同源主壳嵌入，仍阻断外站点击劫持；若某套部署无法下发该响应头，主壳自动退化为顶层同源导航，视觉主题仍统一。 | captain／部署 |
| Q3 | `laiyipao/miniapp` H5 独立子路径 | 优先部署层反向代理到 `/laiyipao-h5/`，避免改 `vite.config.ts`；无法代理时按 §3.1 采用顶层同源导航 | captain／部署 |
| Q4 | 命令面板主壳统一与子应用既有面板的关系 | 嵌入态 `Ctrl/⌘ + K` 转发主壳；独立运行态维持既有面板与测试契约 | captain／t3/t4/t5 |
| Q5 | oa4rust `Content-Security-Policy-Report-Only` 的 `frame-src 'none'` | 不修改；该指令仅影响子应用内部嵌入，不阻止主壳嵌入 | t4／t7 复核 |

### 7.1 Q2 部署响应头示例（同源 iframe 挂载）

`laiyipao/admin`（以及需要被主壳嵌入的同源子应用）由反向代理 / 静态托管下发：

```http
Content-Security-Policy: frame-ancestors 'self'
```

并**移除** `X-Frame-Options: DENY` 与 `Content-Security-Policy: frame-ancestors 'none'`。`frame-ancestors 'self'` 只允许同源页面嵌入，外站点击劫持仍被阻断；浏览器会忽略 `<meta>` 中的 `frame-ancestors`，因此这条只能由 HTTP 响应头下发，仓库 CSP meta 与 `csp_meta.test.ts` 保持不变。未配置该响应头时，主壳检测到嵌入被拒会自动改用顶层同源导航，功能与主题不中断。

---

## 8. 验收核对清单（t1 交付）

- [x] 覆盖五端（oa4rust desktop、oa4rust/mobile H5、laiyipao/admin、laiyipao/miniapp H5、augmentor/web）与各自基线路径
- [x] 定义品牌语义层 / 共享 `--pct-*` 层 / PC 专属玻璃层的双轴分层与反向别名方向
- [x] 固化 v4 纯 GLASS 满档与「底层自动兜底、不对用户暴露降级选项」边界
- [x] 定义统一 PC 主壳同源路由、同源 iframe 挂载与 `pct-shell` v1 `postMessage` 主题同步协议
- [x] 定义 uni-app H5 CSS 兼容边界（rpx、backdrop-filter、color-mix/@property、es2020、仅 H5）
- [x] 列出三项目契约测试的保留／放宽／新增清单与逐条等价守卫
- [x] 明确 t2–t8 交付边界、部署前置条件与开放问题
- [ ] t2–t8 按本契约落地并由 t7 集成验收全绿（下游任务，非 t1 范围）
