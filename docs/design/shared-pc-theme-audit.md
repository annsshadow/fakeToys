# 三项目 PC 前端现状盘点与共享主题接入契约

> 面向 **oa4rust（企业 OA 桌面 Web）/ laiyipao（游戏运营后台 admin）/ augmentor（AI 训练数据平台 web）** 统一 PC 主题的**只读审计**与**接入契约**。
>
> - 版本：v1.0 · 盘点日期：**2026-12-29**
> - 作者：frontend-auditor（AgentTeams · shared-pc-theme-2026，任务 t2）
> - 性质：**只读盘点**。未修改三个项目的任何源码/配置/锁文件，未读取任何密钥文件，未运行构建或测试（所有结论来自静态源码、配置与 CI 工作流阅读；文中数字为脚本扫描所得，可按附录 A 复算）。
> - 关联文档：主题概念、视觉方向与 Token 草案见 [`docs/design/2026-pc-theme-references.md`](2026-pc-theme-references.md)（trend-researcher）；本文只回答「三个项目现在长什么样、哪些地方碰不得、共享主题包应以什么形态接入」。
> - 路径约定：除特别说明外，路径均为仓库根相对路径（`oa4rust/...`、`laiyipao/...`、`augmentor/...`、`docs/...`）。

---

## 0. 摘要（先看这一页）

### 0.1 五条结论

1. **三项目同代不同源。** 三者都是 Vite 8 + Node 22 的现代 SPA，但样式体系完全独立：oa4rust 是 Tailwind v4 `@theme` + 自研 `o2-*` 语义 CSS（**唯一令牌源、明暗双主题**）；laiyipao admin 是 Element Plus 暗色单主题 + `--lyp-*` 令牌映射 `--el-*`（**与小程序双端契约锁定**）；augmentor 是 AntD 6 默认亮色、**几乎没有令牌**（38 行全局 CSS + 414 处内联 `style`）。三者之间没有任何共享的主题包、组件库或 CSS 文件。
2. **三项目都已用"契约测试"把现有视觉钉死，主题不能"改值"，只能"加层"。** oa4rust 的 `C9.designSystemConvergence.contract.test.ts` 断言 `apps/desktop/src/styles` 目录下**有且仅有** `o2-design.css` 一个文件，`designTokens.ratchet.contract.test.ts` 限制 `.vue/.css` 里的硬编码色与 px 上限；laiyipao 的 `designTokens.contract.test.ts` 锁定 `--lyp-*` 与 `--el-*`（五元素色、文本四阶对比度、动效值、与 `laiyipao/miniapp` 的版本一致），`hardcodedColors.contract.test.ts` 禁止 `.vue` 样式出现颜色字面量。**任何"把现有令牌改成 2026 草案值"的方案都会直接打红 CI。**
3. **三项目接入难度极不对称。** oa4rust 最适合作为首个验证场（已有 `data-theme` 双主题、令牌集中在单文件、组件已 `o2-*` 化）；laiyipao 需新增亮色能力且受 CSP + 首屏预算（raw 220KB / gzip 80KB，现测 161 / 62KB，余量约 59KB / 18KB）强约束；augmentor 最大工作量在于 **414 处内联样式优先级高于任何样式表**、AntD 6 主题需走 `ConfigProvider` token 映射、ECharts 颜色硬编码在 `option` 里。
4. **共享主题包应当是"框架无关的 CSS 令牌 + 特效层 + 三个薄适配器"，零运行时依赖、不改三项目构建器。** 公共层只用 `--pct-*` 命名空间、`.pct-*` 类与 `data-pct-*` 属性；每个项目一个适配器负责把公共令牌映射到自己的既有变量/组件库 token（oa4rust：`--canvas/--surface/--ink/--brand/--hairline/...`；laiyipao：只映射 `--el-*` 与新增变量、**不动** `--lyp-*` 值；augmentor：AntD `ConfigProvider.theme` + `index.css` 追加 + 逐步替换内联样式）。公共包**不提供** Vue/React 组件实现，组件层在示例 Demo 验证后再决定是否各端薄封装。
5. **隔离策略：物理隔离 + 命名空间隔离 + 每项目独立开关与独立 PR。** 主题源码不放进 `oa4rust/frontend/apps/desktop/src/styles`（会触发 C9 红）、不放进 `laiyipao/admin/src/styles`（会碰双端令牌契约）、不替换 `augmentor/web/src/index.css`（会碰 AntD 基线）；三项目在用户批准前**零改动**，批准后每项目一次"一处 import + 一个根属性 + 一个独立 feature flag"的可回滚接入，CI 守卫只增不改。

### 0.2 三个"碰不得"的红线

| # | 红线 | 出处（证据） |
|---|---|---|
| 1 | oa4rust desktop `src/styles/` 只能有 `o2-design.css` 一个文件；不得新增 CSS 文件到该目录 | `oa4rust/frontend/apps/desktop/src/contracts/C9.designSystemConvergence.contract.test.ts` |
| 2 | laiyipao admin `src/styles/tokens.css` 的值与 `laiyipao/miniapp/src/styles/tokens.css` 成对锁定（版本、五元素 hex、文本对比度、动效）；`.vue` 的 `<style>` 中不得出现颜色字面量 | `laiyipao/admin/tests/designTokens.contract.test.ts`、`hardcodedColors.contract.test.ts` |
| 3 | augmentor 的 414 处内联 `style={{...}}` 覆盖一切外部样式表；主题若只加 CSS 而不改内联/不改 `ConfigProvider` token，大部分页面不会变 | `augmentor/web/src/**` 静态扫描（见 §4.3） |

---

## 1. 盘点范围、方法与边界

### 1.1 范围

| 项目 | 盘点对象 | 说明 |
|---|---|---|
| oa4rust | `oa4rust/frontend/apps/desktop`（PC 桌面 Web）、`oa4rust/frontend/packages/{ui,sdk,core,apis,locales}`、`oa4rust/vitest.config.ts`、`oa4rust/package.json`、`.github/workflows/oa4rust-web.yml` | `oa4rust/mobile`（uni-app）与 `oa4rust/backend` 不在范围，仅在 CI/工作区处提及 |
| laiyipao | `laiyipao/admin`（Vue 3 运营后台 + 玩家玩法文档站）、`.github/workflows/laiyipao-ci.yml`；`laiyipao/miniapp/src/styles/tokens.css` 仅作为令牌契约对照 | `laiyipao/server`、`laiyipao/miniapp` 其余部分不在范围 |
| augmentor | `augmentor/web`（React 19 + AntD 6）、`.github/workflows/ai-platform-ci.yml`、`scripts/check-warnings.mjs` 中的 augmentor-web 项 | `augmentor/api`、Python 后端不在范围 |

### 1.2 方法

- 用仓库内 `tmp/`（gitignored）下的只读 Node 脚本做静态扫描：文件清单/行数、`import` 统计、CSS 自定义属性定义与使用计数、`.vue` 的 `<style>` 段硬编码字面量统计、内联 `style={{` 计数。
- 阅读 `package.json`、`vite.config.ts`、`vitest.config.ts`、`index.html`、入口文件、路由表、令牌 CSS、关键布局组件与契约测试源码。
- 阅读 `.github/workflows/{oa4rust-web,laiyipao-ci,ai-platform-ci,warnings-gate}.yml` 中与前端相关的 job。
- 阅读 `docs/STRUCTURE.md`、`docs/README.md`、`docs/shared/solutions/` 目录（59 篇，仅 1 篇与 Vue SPA 壳路由相关，无主题类沉淀），以及 `docs/design/2026-pc-theme-references.md` 的 §7.3、§8（用于对齐命名与接入建议）。

### 1.3 明确未做

- **未运行**任何 `pnpm/npm install/build/test/lint`，未启动 dev server；文中「门禁」均为工作流/脚本/配置中声明的命令，不代表本次已验证其当下全绿。
- **未打开**任何 `.env`、`.local.keys`、`*.token`、凭据脚本或 `.agent-teams` 日志。
- **未改动**三个项目的任何文件；仅新增本文件。`docs/design/` 为任务指定输出位置（注：`docs/STRUCTURE.md` 的目录约定目前只列 `projects/shared/work/site` 四类，尚未列入 `design/`，建议收口时由队长补进 `STRUCTURE.md` 或在批准后迁移，见 §11）。

---

## 2. 三项目对照总表

### 2.1 技术栈与版本（来自各自 `package.json` 声明）

| 维度 | oa4rust desktop | laiyipao admin | augmentor web |
|---|---|---|---|
| 包名 / 版本 | `@oa4rust/desktop` 0.1.0 | `laiyipao-admin` 0.1.0 | `ai-augmentor-web` 3.0.0（private） |
| 框架 | Vue `^3.5.13` + vue-router `^5.5.3` + pinia `^4.1.0` | Vue `^3.5.46` + vue-router `^5.5.3` + pinia `^4.1.0` | React `^19.3.1` + react-dom `^19.3.1` + react-router-dom `^7.18.7` |
| 数据层 | `@tanstack/vue-query ^5.108.4`（27 个文件在用）+ `@oa4rust/sdk` | `src/api/*` + `pinia` | `axios ^1.22.0` + `zod ^4.6.7`（`services/api.ts` ≈78KB） |
| UI 组件库 | `@oa4rust/ui`（自研，14 个 `.vue`）+ Tailwind v4 仅作令牌/工具类 | `element-plus ^2.14.9` + `@element-plus/icons-vue ^2.3.2`（按需自动引入） | `antd ^6.7.4` + `@ant-design/icons ^6.3.4`（约 35 个组件） |
| 图表 | `echarts`（4 个文件：`EChartsView.vue` 等） | `echarts ^6.1.0`（Dashboard 等） | `echarts ^6.1.0` + `echarts-for-react ^3.1.0`（按需注册 Bar/Pie/Radar） |
| 编辑器/其它 | `codemirror`（`ScriptCodeEditor.vue`、`SqlEditor.vue`） | — | — |
| 样式方案 | Tailwind CSS `4.3.5`（`@tailwindcss/vite`）+ 手写 `@layer base` 组件类 + 44 个 `.vue` 的 scoped CSS | 纯手写 CSS（2 个文件 684 行）+ 18 个 scoped `<style>` | 仅 `src/index.css` 38 行 + 414 处内联 `style`（**0 处 `className`**） |
| 图标 | 主要用 `@oa4rust/ui` 内嵌 SVG / 字符 | `@element-plus/icons-vue` | `@ant-design/icons` |
| 构建 | Vite `^8.3.5` + `@vitejs/plugin-vue ^6.0.11` | Vite `^8.4.1` + `@vitejs/plugin-vue ^6.0.11` | Vite `^8.4.5` + `@vitejs/plugin-react ^6.3.1` |
| TypeScript | `^5.9.3` | `~6.0.3` + `vue-tsc ^3.3.14` | `~5.9.3` |
| Lint | Biome（`oa4rust/biome.json`，`biome check --error-on-warnings .`） | ESLint 10.17.0 + typescript-eslint 8.75.0（`eslint src scripts vite.config.ts`） | ESLint 10.17.0 + typescript-eslint 8.77.0 + Prettier 3.10.3（`eslint . --max-warnings 0`） |
| 测试 | Vitest（根 `oa4rust/vitest.config.ts`，`environment: node`）+ Playwright（live & mocked） | Vitest `^5.1.2` + `@vue/test-utils ^2.6.0` + jsdom | Vitest `^5.1.2` + `@testing-library/react ^16.3.3` + jsdom |
| 包管理 / Node | pnpm 11.25.0（corepack 钉死）/ Node 22 | pnpm 11.25.0 / Node 22 | npm（`package-lock.json`）/ Node 22 |
| 工作区 | `oa4rust/pnpm-workspace.yaml`（`frontend/apps/*`、`frontend/packages/*`、`mobile`） | 独立目录（无 workspace） | 独立目录（无 workspace） |
| 依赖声明中的"僵尸" | `naive-ui ^2.45.3`、`unocss ^66.13.0`、`motion-v 2.13.0`、`lucide-vue-next 1.0.0`、`vue-sonner 2.0.9`、`@vueuse/core 15.1.0` 在 desktop `package.json` 中，但非测试源码**未发现 import**；`packages/ui` 仍声明 `naive-ui`、`unocss` 并保留 `unocss.config.ts` | 无 | 无 |

> 结论：**不存在"引入一个框架就能三端通用"的现成依赖**；唯一三端都有的运行时是 ECharts（oa4rust、laiyipao、augmentor 都用 ECharts，但封装方式各不相同：oa4rust 自研 `EChartsView.vue`、laiyipao 直接 `echarts`、augmentor 用 `echarts-for-react/lib/core` + 按需注册）。

### 2.2 设计令牌与主题机制

| 维度 | oa4rust desktop | laiyipao admin | augmentor web |
|---|---|---|---|
| 令牌真源 | `oa4rust/frontend/apps/desktop/src/styles/o2-design.css`（514 行 / 30.5KB，**唯一样式文件**） | `laiyipao/admin/src/styles/tokens.css`（116 行，"唯一真源"） | **无令牌文件**；仅 AntD 6 默认 seed token + `theme.useToken()` 在 `App.tsx` 取 `colorBgContainer`/`borderRadiusLG` |
| 命名前缀 | Tailwind `@theme`：`--color-*`、`--spacing-page`、`--radius-card`、`--shadow-elev-*`、`--ease-out`；`:root` 语义别名：`--canvas/--surface/--surface-2/--ink/--ink-secondary/--ink-muted/--hairline/--brand/--brand-strong/--brand-soft/--success/--danger/--color-warning/--color-error/--color-info/--on-brand/--bg-*/--text-*/--border-subtle/--shadow-*/--glass-*/--control-height-*/--sidebar-*/--topbar-height/--tabbar-height`；另有 `--ai-*` 系列 | `--lyp-*`（表面 5 档、文本 4 阶、品牌/语义、玻璃 4 个、圆角/间距/字号、AI 4 个、动效 4 个、z 4 个、admin 专属若干）+ `--el-*`（五元素：`--el-fire #ff6b35`、`--el-ice #58a6ff`、`--el-lightning #ffd33d`、`--el-corrosion #7ee787`、`--el-kinetic #c9a7ff` 及 `-soft`/`-ink`） | 无 CSS 变量；仅 AntD token 对象（`colorPrimary` 默认 `#1677ff` 等） |
| 颜色值取向 | **亮色为 `:root` 默认**（`--canvas #f6f7f9`、`--surface #ffffff`、`--ink #0b1220`、`--brand #4f46e5`），暗色覆盖（`--canvas #080b12`、`--surface #111623`、`--ink #f7f9fc`、`--brand #818cf8`） | **仅暗色**：`--lyp-bg #0b0f14`、`--lyp-panel #141a21`、`--lyp-panel-2 #1a222c`、`--lyp-panel-3 #212b37`、`--lyp-text #e6edf3`、`--lyp-accent #ff6b35`（橙红）、`--lyp-border #2b3540` | AntD 默认亮色 |
| 主题切换 | **已有完整机制**：`packages/sdk/src/theme.ts` 的 `createThemeProvider()` / `useTheme()`；`ThemeMode = 'dark' \| 'light'`，默认 `dark`；`applyTheme` 在 `<html>` 上设 `data-theme` 并同步 `<meta name="theme-color">`；`localStorage` 持久化；未存过时跟随 `prefers-color-scheme`；监听 `storage` 事件做跨标签同步。`AppShell.vue` 有 `button.theme-toggle[aria-label="切换主题"]` | **没有**：`index.html` 写死 `<html lang="zh-CN" class="dark">`，无 toggle、无 `prefers-color-scheme`、无 `data-theme`（源码扫描 0 命中） | **没有**：`main.tsx` 仅 `<ConfigProvider locale={zhCN}>`，无 `theme`、无 `darkAlgorithm`、无 `cssVar`；全仓无 toggle、无 `prefers-color-scheme`（仅测试 `setup.ts` mock `matchMedia`） |
| 暗色选择器 | `:root.dark, html.dark, [data-theme="dark"]`（同时兼容 class 与属性） | `html.dark`（`main.css` 内把 EP dark 变量重绑到 `--lyp-*`） | 不适用 |
| 与组件库的关系 | 组件全部自研（`o2-*` 类 + scoped CSS），无第三方 UI 库运行时依赖 | Element Plus `dark/css-vars.css` 提供 `html.dark` 下的 `--el-*` 基线，`main.css` 再覆盖为 `--lyp-*` 派生值 | AntD CSS-in-JS 运行时生成样式；仅 8 条全局 CSS 覆盖（`.ant-layout-sider`、`.ant-layout-header`、`.ant-table-wrapper`、`.ant-card`、`.ant-form-item`、`.ant-space`） |
| 玻璃 / 特效 | 令牌含 `--bg-glass`、`--glass-bg`、`--glass-border`、`--glass-blur` 与 `--ai-glass-*`、`--ai-gradient-*`、`--ai-skeleton-*`；`o2-design.css` 有 `shimmer`/`ai-shimmer` keyframes 与 `prefers-reduced-motion` 守卫 | 令牌含 `--lyp-glass-bg rgba(20,26,33,.82)`、`--lyp-glass-border`、`--lyp-glass-blur blur(16px) saturate(1.2)`；`main.css` 有 `.glass-surface`（含 `@supports` 回退）、`.skeleton-row`/`lyp-skeleton-shimmer`、`lyp-page-in`、按钮按压微交互、`reduced-motion` 守卫 | 无任何玻璃/动效令牌；仅 AntD 自带动效 |
| 字体 | `--font-sans: Inter, "PingFang SC", "Microsoft YaHei", sans-serif`（无 webfont 外链，Inter 命中本机才生效） | Element Plus 默认字体栈（`main.css` 未自定义 `--el-font-family`） | `index.css` 的 `body { font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif }` |

### 2.3 布局、页面与可复用结构

| 维度 | oa4rust desktop | laiyipao admin | augmentor web |
|---|---|---|---|
| 路由模式 | `createWebHistory('/oa4rust/')`，`base: '/oa4rust/'` | `createWebHashHistory()`，`base: '/laiyipao-admin/'` | `BrowserRouter basename={import.meta.env.BASE_URL}`，`base: process.env.VITE_BASE \|\| '/'` |
| 应用壳 | `packages/ui/src/components/AppShell.vue`（617 行）：`<nav class="sidebar-nav" aria-label="主导航">`、`.theme-toggle`、`<header class="topbar">`（面包屑、全局搜索 `aria-label="全局搜索"`、通知、用户菜单、工作区标签页）、`<main id="main-content" class="content">`、移动端 `<nav class="tab-bar" aria-label="底部导航">`、命令面板 `dialog aria-label="命令面板搜索"` | `layouts/AdminLayout.vue`（894 行）：`el-container.admin-shell` + `el-aside.sidebar`（216px，分组导航 + 底部"玩家玩法文档站"入口）+ `el-header.topbar`（标题 + 命令面板触发器 + 右侧区）+ `el-main#main-content.content` + 命令面板 `dialog aria-label="命令面板"`（搜索框、`role=listbox` 页面列表） | `App.tsx`：`Layout` → 可折叠 `Sider`（深色 `Menu`，11 项）+ `Header`（`h2` 平台名）+ `Content`（margin 24 的白色圆角容器，内嵌 `Suspense` + `RouteErrorBoundary` + 懒加载页面） |
| 页面数量 | 44 个 `.vue`（含 `views/` 下约 30 个视图/应用 + `components/` 13 个 + `admin/` 子目录）；视图含 Workbench、Approval、Org、Content、Attendance、Calendar、Recycle、JPush、LogViewer、Search、Settings、Personal、ProcessBpmn 等；最大 `AttendanceApp.vue` 2292 行 | 20 个 `.vue`：`LoginView`、`AdminLayout`、12 个后台视图（Dashboard、Retention、Levels、Skills、Equipment、Users、Battles、Recomputes、Defenses、Economy、Content、Seasons）、独立布局的 `WikiView`（2292 行）；最大视图 `ContentView.vue` 1501 行 | 12 个页面：`Dashboard`、`DataManagement`、`Augmentation`、`Quality`、`Security`、`Export`、`Analysis`、`Multimodal`、`Versions`、`Settings`、`System`、`NotFound`；最大 `System.tsx` 1825 行、`Analysis.tsx` 1713 行、`DataManagement.tsx` 1610 行 |
| 命令面板 | 有（`AppShell.vue` + 全局搜索快捷键安装器） | 有（`AdminLayout.vue`，含 `AdminLayout.commandPalette.test.ts`、`.ai.test.ts`） | 无 |
| 登录 | `LoginScreen.vue` + `OAuthCallback.vue` | `LoginView.vue`（`/admin/login`，无令牌/令牌失效由守卫与 API 401 分支送回） | 无（内网工具，无登录页） |
| 页面骨架/状态 | `AsyncState`（29 处）、`EmptyState`（30 处）、`ListLoadError.vue`、`PageSkeleton` 机制 | `PageSkeleton.vue`（+ 契约测试）、`LoadErrorAlert.vue`、`OffsetCapHint.vue`、`el-empty`/`el-skeleton` | AntD `Spin`/`Empty`/`Result`/`Alert` + `ResultError.tsx`、`RouteErrorBoundary.tsx`、`globalErrorGuard.ts` |
| 常见页面模式 | 列表页（工具栏 + 表格 + 分页 + 空/错/载状态）、审批详情（`ApprovalTaskDetail.vue` 601 行）、发起流程（`StartProcessView.vue` 488 行）、设置页 tab、看板卡片 | KPI 条（`.kpi-strip`/`.kpi-label`/`.kpi-value`）、工具栏（`.toolbar`）、表格滚动容器（`.table-scroll`）、`.page-header`、AI 洞察卡（`AiInsightCard.vue`）、`glass-surface` 玻璃卡、Wiki 文档站 | AntD `Card`/`Table`/`Form`/`Tabs`/`Upload`/`Modal`/`Drawer` 风格页面；图表 `QualityChart.tsx`（柱状 + 雷达）+ `Analysis.tsx`（ECharts）；`DataList`、`AugmentForm`、`ExportDialog`、`VersionTimeline` |
| 共享组件 | `@oa4rust/ui` 导出：`AppShell`、`LoginScreen`、`OAuthCallback`、`OrganizationSelector`、`PageHeader`、`NoticeBar`、`SearchForm`、`EmptyState`、`DataTable`、`ConfirmDialog`、`FormDialog`、`Pagination`、`AsyncState`、`StatusTag`；模板使用次数：`EmptyState` 30、`AsyncState` 29、`PageHeader` 20、`NoticeBar` 18、`StatusTag` 16、`Pagination` 12、`ConfirmDialog` 12、`DataTable` 11、`OrganizationSelector` 3、`FormDialog` 1（`SearchForm` 0） | 仅 `components/` 4 个（`AiInsightCard`、`LoadErrorAlert`、`OffsetCapHint`、`PageSkeleton`）+ Element Plus 自动引入组件 | `components/` 8 个（`AugmentForm`、`DataList`、`ExportDialog`、`FileOptionsStatus`、`QualityChart`、`ResultError`、`UrlStateProvider`、`VersionTimeline`）+ hooks 3 个 |

### 2.4 门禁与 CI（声明在配置/工作流中的命令）

| 维度 | oa4rust | laiyipao admin | augmentor web |
|---|---|---|---|
| 工作流 | `.github/workflows/oa4rust-web.yml`（`frontend-qa`、`e2e-live`、`gate`）；`warnings-gate.yml` 另跑 `generated-tests`/`openapi-paths` 等 | `.github/workflows/laiyipao-ci.yml`（`admin`、`miniapp`、`dependency-audit`、`gate`）；`laiyipao-e2e-live.yml` | `.github/workflows/ai-platform-ci.yml`（`frontend-build`、`gate`）；`warnings-gate.yml` 的 `warnings-gate` job |
| 触发过滤 | `oa4rust/frontend/**`、`oa4rust/pnpm-lock.yaml`、`oa4rust/pnpm-workspace.yaml` | `laiyipao/admin/**` | `augmentor/web/**` |
| 安装 | `pnpm install --frozen-lockfile`（Node 22，corepack pnpm 11.25.0） | 同左 | `npm ci --no-audit --no-fund`（Node 22） |
| 静态检查 | `pnpm typecheck`（全包 `tsc --noEmit`）；根 `lint` = `biome check --error-on-warnings .` | `pnpm type-check`（`vue-tsc --noEmit`）、`pnpm lint`（eslint）、CI 还有"类型检查必须真的报错"探针步骤 | `npm run lint`（`--max-warnings 0`）、`npm run format:check`（prettier）、`npx tsc --noEmit` |
| 测试 | `pnpm test`（根 vitest，`**/*.test.ts`，排除 `mobile/**`）；`pnpm test:a11y`（`tests/a11y/pages.a11y.test.ts` + `a11y-exemptions.json`，axe-core jsdom）；`pnpm test:coverage`（阈值：全局 statements 97 / branches 84，分作用域另有 lines/functions 门槛）；`pnpm test:mobile*` | `pnpm test`；`pnpm test:coverage`（阈值 statements 81 / branches 80 / functions 86 / lines 84）；`vitest.config.ts`：jsdom、`tests/**/*.test.ts`、约 90 个测试文件 | `npm run test:coverage`（v8，`src/services/**` 阈值 lines/functions/branches/statements 各 70；`npm run test` 不校验阈值） |
| 构建 | `pnpm build`（desktop → `oa4rust/dist/web`）；`pnpm --filter @oa4rust/mobile build:h5`、`build:mp-weixin` | `pnpm build`（`vue-tsc --noEmit && vite build`） | `npm run build`（`tsc --noEmit && vite build`） |
| 体积/产物门禁 | Vite `chunkSizeWarningLimit: 1000`；CI 未调用额外体积脚本 | `pnpm size:check`（`scripts/size-report.mjs`：首屏 raw ≤ 220KB、gzip ≤ 80KB；当前实测 161 / 62KB） | `build:check`（`scripts/check-dist.mjs`：入口 JS 恰好 1 份且 ≤ 50KB；11 个页面 chunk 齐全且每个 ≤ 100KB；`vite.config.ts` 中 `chunkSizeWarningLimit: 1200` 与 `manualChunks` 分组：icons → antd → echarts → react）。**注意：`ai-platform-ci.yml` 的 `frontend-build` 只跑 `npm run build`，未调用 `build:check`** |
| 其它守卫 | `pnpm gen-api-tests` 后 `git diff --exit-code` 防漂移；Playwright mocked 用例含 `shell-reflow`、`shell-drawer-keyboard`、`pages.usability` 等 | `csp_meta.test.ts`、`bundle_size.test.ts`（Element Plus 按需）、`designTokens.contract.test.ts`、`hardcodedColors.contract.test.ts`、`textContrast.test.ts`、`focusVisible.contract.test.ts`、`skipLink.test.ts`、`PageSkeleton.contract.test.ts`、`R3SixComponents`/`R4FourViews`/`R5FourViews`/`R588`/`R590` 一致性契约 | `warnings-gate.yml` 运行 `node scripts/check-warnings.mjs --only rust-lints,llm-lab,augmentor-web`（会先 `npm ci`）；无样式类守卫 |

---

## 3. oa4rust desktop 详述

### 3.1 结构

```
oa4rust/
├─ package.json            # 根脚本：dev/build/preview/lint(biome)/typecheck/test/test:a11y/test:coverage/test:contracts/test:e2e/gen-api-tests
├─ vitest.config.ts        # environment: node；include **/*.test.ts；排除 mobile/**；覆盖率阈值见 §2.4
├─ biome.json              # css.parser.tailwindDirectives: true（允许解析 @theme/@import "tailwindcss"）
├─ pnpm-workspace.yaml     # frontend/apps/*、frontend/packages/*、mobile（含大量 overrides，锁定 vite@8.3.7 等）
└─ frontend/
   ├─ apps/desktop/        # 409 文件：.ts 357（多数为 *.test.ts）、.vue 44、.css 1、.html 2、.json 3、.svg 1、.js 1
   └─ packages/{ui,sdk,core,apis,locales}
```

- `apps/desktop/src/` 子目录：`views/`（240 个文件，其中 `.vue` 约 30 个，其余为 `*.test.ts` / `*.contract.test.ts` 及少量纯逻辑 `.ts`）、`components/`（13 个文件 + `admin/`）、`composables/`（2）、`contracts/`（27）、`utils/`（95）、`styles/`（**仅 `o2-design.css`**）。
- `packages/ui/src/`：59 文件（36 `.ts`、14 `.vue`、7 `.css`）——`components/`、`views/OAuthCallback.vue`、`theme/{dark,tokens,ai-tokens,button,table,list,modern}.css`、`unocss.config.ts`、`index.ts`。
- `packages/{sdk,core,apis,locales}` 分别 28 / 40 / 22 / 3 个文件；desktop 通过 Vite alias `@oa4rust/{sdk,ui,locales}` 指向源码。

### 3.2 入口与构建

- `apps/desktop/vite.config.ts`：`base: '/oa4rust/'`；插件仅 `vue()` + `tailwindcss()`；`build.outDir: '../../dist/web'`、`emptyOutDir: true`、`chunkSizeWarningLimit: 1000`；`manualChunks` 按包名分组 `vue`（vue/vue-router/pinia）、`query`、`echarts`、`codemirror`；dev server `port: 5173`、`host: true`、带 CSP-Report-Only 响应头，代理 `/oa4rust-api`（rewrite 去前缀 → `http://localhost:3000`）、`/oa4rust-ws`、`/api`、`/ws`、`/openapi`。
- `apps/desktop/src/main.ts`（344 行）：`import '@oa4rust/ui'`（副作用）、`AppShell.vue`、`LoginScreen.vue`、`OAuthCallback.vue`、`'./styles/o2-design.css'`（注释：Tailwind v4 tokens + 语义色 + Inter，**必须在组件样式之前加载**）；`api.setBase('/oa4rust-api')`、`setWebSocketBase('/oa4rust-ws')`；`createWebHistory('/oa4rust/')`；路由守卫（未登录 → `/login`；`meta.roles` 含 `admin` 才放行管理页）；`router.afterEach` 同步 `document.title` 与路由播报；`QueryClient`（`staleTime` 5 分钟，mutation `retry: 0`）；`createThemeProvider().init()`；安装一组全局可访问性增强器（`installViewModalManager`、`installSkipLink`、`installFormErrorA11y`、`installTableA11y`、`installLabelA11y`、`installLoadingA11y`、`installProgressA11y`、`installSearchFieldA11y`、`installGlobalSearchShortcut`）；挂载 `#o2-app-root`。
- `apps/desktop/index.html`：`<html lang="zh-CN">`、`<meta name="theme-color" content="#060913">`、`<div id="o2-app-root">`。
- 路由（`main.ts` 内定义，规范路径）：`/login`；`AppShell` 子路由 `'' → /workbench/today`、`/workbench/today|todo|messages`、`/approval/todo|done|started|start|draft|cc|detail/:id`、`/org/directory|team|person/:id|accounts`、`/content/documents|channels` 等（另有 admin、OAuth 回调相关视图）。`OAuthCallback.vue` 负责第三方登录回跳。

### 3.3 令牌四层（`o2-design.css`）

`o2-design.css` 注释自称"桌面端唯一令牌源（C9 四层收敛）"，结构为 **tokens（`@theme` + `:root`）→ primitives（`@layer base`）→ components → responsive/reduced-motion**：

1. **Tailwind v4 `@theme`**（编译为 `:root` 变量并生成工具类）：`--font-sans`；`--color-canvas #f6f7f9`、`--color-surface #ffffff`、`--color-surface-2 #f1f3f6`、`--color-ink #0b1220`、`--color-brand #4f46e5`、`--color-brand-strong #4338ca`、`--color-brand-soft rgb(79 70 229 / 12%)`、`--color-success #059669`、`--color-danger #dc2626`；`--spacing-page: 32px`、`--radius-card: 16px`、`--shadow-elev-1..3`、`--ease-out: cubic-bezier(.16,1,.3,1)`。
2. **`:root` 语义别名**（亮色默认，`color-scheme: light`）：表面/文字/品牌/语义色（`--canvas/--surface/--surface-2/--ink/--ink-secondary #475569/--ink-muted #5b6673/--hairline rgb(15 23 42 / 8%)/--brand/--brand-strong/--brand-soft/--success/--danger`）、告警四色（`--color-warning #92400e`、`--color-error #991b1b`、`--color-info #4f46e5`）、`--on-brand #ffffff`、`--text-primary..muted`、`--bg-base=canvas`、`--bg-surface`、`--bg-elevated=surface-2`、`--border-subtle=hairline`、`--bg-hover`、`--color-primary=brand`、`--color-primary-soft`、`--color-accent=brand-strong`、`--o2-primary`、`--shadow-card/glow/panel`、`--border-glow`、`--bg-overlay`、`--bg-glass rgb(255 255 255 / 80%)`、`--glass-bg`、`--glass-border`、`--glass-blur blur(16px)`、`--text-inverse`、控件高度 `--control-height-sm/md/lg: 32/40/48px`、`--touch-target-min: 44px`、字号 `xs..3xl: 12,13,14,16,18,20,24,30px`、行高/字重、`z-index`（base 0 / dropdown 100 / sticky 200 / modal 1000 / toast 1100 / skiplink 1200）、`--sidebar-width: 240px`、`--sidebar-collapsed: 64px`、`--topbar-height: 56px`、`--tabbar-height: 56px`、断点 `0/576/768/992/1200/1536px`。
3. **暗色覆盖** `:root.dark, html.dark, [data-theme="dark"]`（`color-scheme: dark`）：`--canvas #080b12`、`--surface #111623`、`--surface-2 #171e2e`、`--ink #f7f9fc`、`--ink-secondary #cbd5e1`、`--ink-muted #94a3b8`、`--hairline rgb(255 255 255 / 10%)`、`--brand #818cf8`、`--brand-strong #a5b4fc`、`--brand-soft rgb(129 140 248 / 16%)`、`--overlay rgb(0 0 0 / 56%)`、`--color-warning #f59e0b`、`--color-error #ff8080`、`--color-info #818cf8`、`--success #10b981`、`--on-brand #0b1020`、`--text-inverse #0b1020`、`--bg-glass rgba(13,21,37,0.65)`，以及 `--ai-*` 系列（`--ai-indigo #6366f1`、`--ai-cyan #22d3ee`、`--ai-gradient-brand/surface/text`、`--ai-glass-bg rgba(13,21,37,0.55)`、`--ai-glass-border rgba(148,163,184,0.16)`、`--ai-glass-shadow`、`--ai-shadow-3`、`--ai-skeleton-base/shine`、`--ai-cmd-backdrop rgba(6,9,19,0.6)`、`--ai-grid-unit 8px`、`--ai-grid-1..8`）。
4. **`@layer base` 与组件原语**：`.page-shell`（max-width 1600px）、`.o2-card`、`.o2-table`/`.o2-table-wrap`、`.o2-list`/`.o2-list-row`/`.o2-row-*`、`.o2-kv`、`.o2-num`、`.o2-muted`、`.o2-brand`、`.o2-drawer-backdrop`/`.o2-drawer-close`/`.o2-drawer-panel` + `@keyframes o2-drawer-in`、`body` 基础样式；`shimmer`/`ai-shimmer` 关键帧、`prefers-reduced-motion: reduce` 守卫、`@media (max-width:720px/1040px)` 响应式、暗色下的品牌实底前景覆盖、亮色下回收站主按钮对比度修正（R501/R525）。

**实际使用面（静态计数）**：44 个 desktop `.vue` 共 1296 行样式、引用 51 个不同变量，Top：`--space-2`(100)、`--ink-muted`(98)、`--brand`(97)、`--space-3`(76)、`--surface-2`(63)、`--ink`(59)、`--hairline`(55)、`--space-4`(55)、`--ink-secondary`(54)、`--radius-md`(45)、`--radius-sm`(39)、`--border-subtle`(38)、`--font-size-xs`(37)、`--duration-fast`(36)、`--brand-soft`(33)。**校验：desktop `.vue` 中引用的全部 `var(--*)` 均能在 `o2-design.css` 找到定义（无悬空变量）**。`packages/ui` 的 14 个 `.vue` 共 773 行样式、69 个变量（Top：`--space-2` 31、`--space-4` 21、`--color-primary` 18、`--shell-brand` 18、`--text-muted` 17、`--transition-fast` 16、`--shell-hairline` 15；其中 `--shell-*` 由 `AppShell.vue` 自身定义）。

### 3.4 遗留层：`packages/ui/src/theme/*.css` 已不在桌面构建链路

- `packages/ui/package.json` 的 `exports` 指向 `dist/index.js` 与 `dist/style.css`，`index.ts` 未 import 任何 CSS；desktop `main.ts` 只 import `./styles/o2-design.css`。因此 `theme/{dark,tokens,ai-tokens,button,table,list,modern}.css`（旧版移动端/共享主题）**当前不会被 desktop 产物加载**，仅被对比度/契约测试当作参照读数（如 `nonTextContrast`、`textContrast`、`semanticColorContrast`、`semanticTintContrast`、`R490.onBrandContrast`、`R508.calendarBorderFix` 等读取 `packages/ui/src/theme/dark.css` 或 `ai-tokens.css`）。
- 其中 `dark.css` 的 `[data-theme="dark"]` 块定义了一套旧命名（`--color-primary #818cf8`、`--on-brand #0b1020`、`--bg-base #060913`、`--bg-surface #0d1525`、`--bg-elevated #131e33`、`--bg-glass rgba(13,21,37,.65)`、`--text-primary #f0f6fc`、`--text-secondary #8b9dc3`、`--text-muted #7b8aa8`、`--border-subtle`、`--border-active`、`--glass-bg`、`--glass-border`、`--glass-blur`、`--shadow-card/glow/panel`、`--radius-*`、`--transition-fast/normal/slow`、`--sidebar-width/collapsed`、`--topbar-height`、`--tabbar-height`）；`[data-theme="light"]` 块与 `theme.themeColor.contract.test.ts` 的亮色 `theme-color` 断言（`#f0f4f8`）绑定。
- **含义**：共享主题**不能**把 `packages/ui/src/theme/*.css` 当作"现成的公共令牌层"直接改——它们既是测试读数基线，又不进产物；改它们会打红 oa4rust 的对比度契约，却不会让桌面 UI 变化。

### 3.5 门禁/契约测试清单（主题接入必须保持全绿）

| 测试 | 钉住的内容（摘要） |
|---|---|
| `apps/desktop/src/contracts/C9.designSystemConvergence.contract.test.ts` | `o2-design.css` 含 `@import "tailwindcss";` 且在 `@theme {` 之前；`@theme` 九个 `--color-*` 令牌；`:root` 语义别名；`@layer base {`；分层注释；**`readdirSync(app/styles)` 必须恰好等于 `['o2-design.css']`**；`.vue` 中 `o2-*` 类引用数 ≥ 555；Vite 插件含 `tailwindcss`+`vue` 且**不含** `unocss`；`manualChunks('.../naive-ui/...')` 为 `undefined`；`main.ts` 不含 `naive-ui`/`NConfigProvider`；挂载 `#o2-app-root` |
| `apps/desktop/src/contracts/designTokens.ratchet.contract.test.ts` | 扫描 desktop `src` 下所有 `.vue`/`.css`（除 `o2-design.css`）：硬编码 HEX 必须在白名单（`EChartsView.vue #64748b`、`ScriptWorkbench #fff`、`SqlEditor #7fdbca`、`AnnouncementAdmin #2563eb/#fff`、`AttendanceApp #fff`、`CalendarApp #1462be/#fff`、`RecycleApp #000/#fff`），否则失败；每个文件的硬编码 px/rem 数不得超过 `PX_MAX` 上限（如 `AttendanceApp.vue` 150、`CalendarApp.vue` 100、`Personal.vue` 85、`RecycleApp.vue` 60、`Settings.vue` 58、`ScriptWorkbench` 44、`LogViewerApp.vue` 40、`AnnouncementAdmin.vue` 30、`OrgDirectoryView.vue` 28、`JPushApp.vue` 27、`EndpointFold` 21、`ContentFilesView.vue` 19、`SearchApp.vue` 14、`AdminTable` 12、`ListLoadError.vue` 12，其余 1–10，未列出的文件上限 0） |
| `utils/aiDesignTokens.contract.test.ts`、`utils/reducedMotion.contract.test.ts`、`utils/skipLink.contract.test.ts`、`contracts/colorScheme.contract.test.ts`、`contracts/R525.desktopVisualRhythm.contract.test.ts` | `ai-*` 令牌与 `reduced-motion` 守卫集中在 `o2-design.css`；`main.ts` 导入 `./styles/o2-design.css`；无旧主题双轨；`data-theme` 驱动 `color-scheme`；`o2-design.css` 不得出现裸 `padding: 12px/20px/32px` |
| `views/R501.recyclePrimaryContrast.contract.test.ts`、`views/R508.calendarBorderFix.contract.test.ts`、`views/R490.onBrandContrast.contract.test.ts`、`utils/nonTextContrast`、`utils/textContrast`、`utils/semanticColorContrast`、`utils/semanticTintContrast`、`main.test.ts`、`packages/ui/src/components/AppShell.layoutTokens.contract.test.ts` | 精确对比度数学与值（基于 `dark.css` 的 `#818cf8`/`#0b1020` 等）；`o2-design.css` 中 `.btn-primary` 规则**恰好 1 条**；`AppShell` 布局令牌 240/64/56px、z 100/200、0.6s 等；`main.ts` 不得出现 Naive UI |
| `oa4rust/tests/a11y/pages.a11y.test.ts`（`pnpm test:a11y`） | axe-core（jsdom）页面级可访问性门禁 + `a11y-exemptions.json` |
| `oa4rust/e2e-mocked/*`（Playwright mocked） | `shell-reflow.spec.ts`、`shell-drawer-keyboard.spec.ts`、`pages.usability.spec.ts` 等壳层可用性/键盘用例 |

### 3.6 可复用页面结构（供主题 Demo 对照）

- **壳**：左侧栏（240px / 折叠 64px）+ 顶栏 56px + 工作区标签页 + 命令面板 + 移动端底栏 56px；`AppShell.vue` 的 DOM 语义（`nav`/`header`/`main`/`dialog` + aria-label）可直接作为三端壳层 Demo 的"企业场景"原型。
- **内容模式**：`PageHeader` + `NoticeBar` + 工具栏 + `DataTable`/`o2-table` + `Pagination` + `AsyncState`/`EmptyState`；`o2-card`/`.page-shell` 栅格；`o2-drawer` 抽屉；`ai-*` 玻璃与渐变。
- **登录页**：`LoginScreen.vue`（可作为 Demo 的 hero 极光/L2 特效落点）。

---

## 4. laiyipao admin 详述

### 4.1 结构与入口

- `laiyipao/admin`：159 文件（`.ts` 129 含测试、`.vue` 20、`.css` 2、`.yaml` 2、`.mjs` 2、`.html` 1）。`src/`：`api/{client.ts,index.ts,types.gen.ts}`、`components/`（4）、`layouts/AdminLayout.vue`、`router/index.ts`、`styles/{tokens.css,main.css}`、`utils/*`、`views/`（14 个视图 `.vue`，含 Login 与独立布局的 Wiki）。
- `index.html`：`<html lang="zh-CN" class="dark">`（**写死暗色**）；CSP `<meta http-equiv="Content-Security-Policy">`：`default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; connect-src 'self' https:; referrer no-referrer`。
- `src/main.ts`：先 `import 'element-plus/theme-chalk/dark/css-vars.css'`（Element Plus 暗色变量只在 `html.dark` 下生效），再 `import './styles/main.css'`；**不** `app.use(ElementPlus)`（全量引入曾实测 901KB / 45%，被 `bundle_size.test.ts` 守卫）；`createPinia()`、`router`、`installSkipLink()`、`mount('#app')`。
- `src/App.vue`：`<el-config-provider :locale="zhCn"><router-view /></el-config-provider>`。
- `vite.config.ts`：`base: '/laiyipao-admin/'`；插件 `vue()` + `Components({ resolvers: [ElementPlusResolver({ importStyle: 'css' })], dts: 'src/components.d.ts' })`；alias `@ → src`；dev `port: 5175`、`host: '127.0.0.1'`、代理 `/api → VITE_API_TARGET || http://127.0.0.1:8080`；`build.chunkSizeWarningLimit: 1500`；`manualChunks` 函数：`echarts → charts`、`vue/vue-router/pinia/@vue → vue`、**不**把 `element-plus` 圈进手动分组（按需由 bundler 切）。
- 路由：`createWebHashHistory()`；`/` → `/admin/dashboard`；`/admin/login`；`/admin` 下 12 个后台视图；`/wiki` → `WikiView`（独立布局，不套 `AdminLayout`）；`*` → `/admin/dashboard`。守卫：无令牌 → 登录页；`/admin/*` 用缓存的 `confirmTokenValid()`（`/admin/me`）兜底；`document.title` 同步；路由播报器。

### 4.2 令牌与主题

- **`src/styles/tokens.css`**（标题"laiyipao 设计令牌 · PC/admin —— 唯一真源"；`:root` 单块，无亮色）：
  - 版本：`--lyp-token-version`（与 `laiyipao/miniapp/src/styles/tokens.css` 的 `--lyp-token-version` **必须相等**，值不在此文档复述）、`--lyp-r3-version`、`--lyp-r6-version`。
  - 表面 5 档：`--lyp-bg #0b0f14`、`--lyp-panel #141a21`、`--lyp-panel-2 #1a222c`、`--lyp-panel-3 #212b37`、`--lyp-border #2b3540`、`--lyp-border-soft #222b35`、`--lyp-shadow 0 6px 20px rgba(0,0,0,.28)`。
  - 文本 4 阶：`--lyp-text #e6edf3`、`--lyp-text-2 #c2ccd6`、`--lyp-muted #9aa5b2`、`--lyp-dim #96a0ad`。
  - 品牌/语义：`--lyp-accent #ff6b35`、`--lyp-accent-2 #ff3d71`、`--lyp-accent-grad linear-gradient(135deg,#ff6b35,#ff3d71)`、`--lyp-success #7ee787`、`--lyp-warning #ffd33d`、`--lyp-danger #ff7b72`、`--lyp-info #58a6ff`、`--lyp-accent-soft rgba(255,107,53,.18)`。
  - 五元素（**双端同值**）：`--el-fire #ff6b35`、`--el-ice #58a6ff`、`--el-lightning #ffd33d`、`--el-corrosion #7ee787`、`--el-kinetic #c9a7ff`，各带 `-soft`（18% 透明）与 `-ink`（`#ff8659/#6fb2ff/#ffd33d/#7ee787/#c9a7ff`）。
  - 玻璃：`--lyp-glass-bg rgba(20,26,33,.82)`、`--lyp-glass-border rgba(255,255,255,.08)`、`--lyp-glass-blur blur(16px) saturate(1.2)`、玻璃文本 muted/dim。
  - 几何/字体：`--lyp-radius 10px`、`--lyp-radius-sm 8px`、`--lyp-gap-* 6/10/14/20px`、`--lyp-fs-* 11/12/13/15/20/26px`。
  - AI：`--lyp-ai-accent #c9a7ff`、`--lyp-ai-ink #d7bfff`、`--lyp-ai-halo rgba(201,167,255,.14)`、`--lyp-ai-glow 0 0 24px rgba(201,167,255,.28)`；`--lyp-progress-track #39465a`。
  - 动效/层级：`--lyp-motion-fast 120ms`、`--lyp-motion-base 240ms`、`--lyp-motion-slow 320ms`、`--lyp-motion-ease cubic-bezier(0.2,0.85,0.3,1.15)`；`--lyp-z-raised 10`、`--lyp-z-popover 100`、`--lyp-z-command 1000`、`--lyp-z-toast 2000`。
  - admin 专属：`--lyp-reaction-soft`、`--lyp-on-accent #fff`、`--lyp-accent-ink #ff9d6b`、`--lyp-overlay rgba(5,8,12,.62)`、`--lyp-login-glow #1a2330`、`--lyp-shadow-lg`、`--lyp-info-border/soft/ink/focus`。
- **`src/styles/main.css`**（567 行）：`@import './tokens.css';` → `html.dark { color-scheme: dark; --el-bg-color: var(--lyp-panel); --el-bg-color-page: var(--lyp-bg); --el-bg-color-overlay: var(--lyp-panel-2); --el-text-color-primary/regular/secondary/placeholder/disabled; --el-border-color*; --el-fill-color*; --el-mask-color*; --el-color-primary: var(--lyp-accent); --el-color-primary-light-3/5/7/8/9/dark-2（橙系派生）; --el-color-success/warning/danger/error/info; --el-box-shadow; --el-border-radius-base }` → 全局 reset/滚动条 → `.page`/`.page-header`/`.page-heading`/`.page-actions`/`.page-title`/`.page-subtitle` → `.toolbar*` → 文本工具类（`.muted/.dim/.num/.hash/.section-title/.flow-pos/.flow-neg/.danger`）→ `.table-scroll` + `@media (max-width:900px)` → Element Plus 细节（`.el-card/.el-table/.el-message-box/.el-descriptions/.el-alert`）→ `reduced-motion` → 间距工具类 → KPI 类（`.kpi-label/.kpi-value/.kpi-sub`）→ `.skip-link` → 全局 `:focus-visible` → `.glass-surface`（`@supports` 回退）→ `.skeleton-row`/`.skeleton-bar`/`lyp-skeleton-shimmer` → `lyp-page-in` 页面入场 + 按钮按压缩放 → `.page > .page-skeleton ~ *` → R3 §1B 六组件栅格响应式。
- **实际使用面**：20 个 `.vue` 中 18 个有 scoped 样式（1466 行、54 个不同变量），Top：`--lyp-border`(35)、`--lyp-muted`(27)、`--lyp-accent`(26)、`--lyp-panel-2`(21)、`--lyp-text`(12)、`--lyp-text-2`(11)、`--lyp-panel`(10)、`--lyp-dim`(10)、`--lyp-fs-xs`(7)、`--lyp-border-soft`(7)、`--lyp-ai-accent`(6)、`--lyp-ai-halo`(4)、`--lyp-motion-fast`(5)、`--lyp-motion-ease`(2)。
- **既有小缺陷（低严重度，记录备查）**：`--lyp-text-1` 在 `views/DashboardView.vue` 中被引用 7 次（如 `.r18-impact-title`、`.r18-ai-title`、`.r20-title`），但 `tokens.css` 未定义该变量（应为 `--lyp-text` 的笔误），当前这些标题颜色回退为继承色。主题接入不应顺手"改值"，如需修复应单独提交并同步 miniapp 契约检查。

### 4.3 门禁/契约测试清单（主题接入必须保持全绿）

| 测试 | 钉住的内容（摘要） |
|---|---|
| `tests/designTokens.contract.test.ts` | 同时读取 admin 与 `miniapp` 的 `tokens.css`/`main.css`/`common.css`：两端 `--lyp-token-version` 相等；五元素 hex 严格等于规范值；文本 `text-2/muted/dim` 对 `bg/panel/panel-2/panel-3` 四种表面对比度 ≥ 4.5:1 且亮度递减；`*-ink` 叠自身 18% soft + `panel-3` 仍 ≥ 4.5:1；`glass-bg` 必须为 `rgba(...)` 且不得等于 `panel-3` 色值，玻璃文字对最坏玻璃底 ≥ 4.5:1；`motion-fast/base/slow/ease` 两端同名同值；两端 `:focus-visible` 全局规则用令牌且带偏移 |
| `tests/hardcodedColors.contract.test.ts` | `src/**/*.vue` 的每个 `<style>` 段（去注释、去 `var(--x, fallback)` 兜底后）不得出现 `#hex`、`rgb/rgba(数字`、`hsl/hsla(数字` 字面量 → **任何新主题的色值必须写在外部 `.css` 文件，不能写进 `.vue` 的 `<style>`** |
| `tests/bundle_size.test.ts` | `main.ts` 不得 `app.use(ElementPlus)` / 不得 import `element-plus/dist/index.css`；`vite.config.ts` 不得把 `element-plus` 圈进 `manualChunks` |
| `tests/csp_meta.test.ts` | `index.html` 必须带 CSP meta 且指令完整 |
| `tests/textContrast.test.ts`、`focusVisible.contract.test.ts`、`skipLink.test.ts`、`PageSkeleton.contract.test.ts`、`DashboardView.chartTokens.test.ts`、`R3SixComponents`/`R4FourViews`/`R5FourViews`/`R588`/`R590` 一致性契约、`AdminLayout.commandPalette*.test.ts`、`a11y.clickTargets.test.ts` | 文本对比度、焦点可见、跳转链接、骨架屏、图表令牌、六大组件与四视图结构、命令面板行为与可访问性 |
| `scripts/size-report.mjs`（`pnpm size:check`） | 首屏（`index.html` 入口静态 import 闭包 + 真正被 link 的 CSS）raw ≤ **220KB**、gzip ≤ **80KB**（当前实测 161 / 62KB） |

### 4.4 可复用页面结构（供主题 Demo 对照）

- **壳**：`AdminLayout.vue` —— 216px 侧栏分组导航 + 顶栏（标题、命令面板触发器、右侧区）+ 主内容区 + 命令面板对话框（含 `role=listbox`、键盘操作、`aria-label`）；`skip-link`；无底部 tab。
- **内容模式**：`.page-header`（标题/副标题/操作区）+ `.toolbar` + `.table-scroll` 表格 + `.kpi-strip`（`.kpi-label`/`.kpi-value`/`.kpi-sub`）+ `.glass-surface` + `.skeleton-row` + `AiInsightCard.vue`；图表（ECharts 6）在 Dashboard 等视图。
- **独立站**：`WikiView.vue`（2292 行，玩家玩法文档站，带目录/搜索/深链）。
- **游戏场景素材**：五元素色 `--el-*`、稀有度/反应链展示（`R16ReactionTimeline`、`R18ReactionDamageImpact`、`R20CombatEfficiency` 等契约与组件）、`--lyp-ai-*` 光晕——可直接为 Demo 的 `data-scene="game"` 皮肤提供配色依据。

---

## 5. augmentor web 详述

### 5.1 结构与入口

- `augmentor/web`：130 文件；`src/` 119 文件（`.tsx` 91 含约 70 个测试/契约文件、`.ts` 27、`.css` 1）。顶层：`.prettierrc.json`、`eslint.config.js`、`index.html`、`package-lock.json`、`scripts/check-dist.mjs`、`tsconfig.json`、`vite.config.ts`、`vitest.config.ts`。
- `index.html`：`<html lang="zh-CN">`、`<title>企业级 AI 训练数据平台</title>`、`#root`、`/src/main.tsx`；**无 CSP meta、无 theme-color、无字体 link**。
- `src/main.tsx`：`installGlobalErrorGuard()`（先于业务代码注册，`unhandledrejection`/`error` 走 AntD `message`）→ `<React.StrictMode><ConfigProvider locale={zhCN}><App /></ConfigProvider></React.StrictMode>`；`import './index.css'`。**`ConfigProvider` 没有 `theme` 属性**。
- `src/App.tsx`（195 行）：`Router basename={import.meta.env.BASE_URL}` → `UrlStateProvider` → `AppLayout`；`Layout`/`Sider collapsible`（深色 `Menu`，11 个菜单项对应 11 条路由，图标来自 `@ant-design/icons`）/`Header`/`Content`；`const { token: { colorBgContainer, borderRadiusLG } } = theme.useToken()` 仅用于 Header/Content 的**内联样式**；`Suspense` fallback 为 `Spin`（`role="status" aria-live="polite" aria-label="页面加载中"`）；`RouteErrorBoundary key={location.pathname}`；11 个 `React.lazy` 页面 + `NotFound`。
- `vite.config.ts`：`base: process.env.VITE_BASE || '/'`；`server.port: 3000`、代理 `/api → http://localhost:8000`；构建前对 `VITE_BASE`/`VITE_API_BASE` 做未替换占位符检查（含 `<`、`>`、引号、空白即抛错）；`chunkSizeWarningLimit: 1200`；`rollupOptions.output.manualChunks` 为函数：`@ant-design/icons → antd-icons-vendor`（必须排在 `@ant-design/` 通配之前）、`antd`/`@ant-design/ → antd-vendor`、`echarts → echarts-vendor`、`react/react-dom/react-router-dom → react-vendor`。
- 页面与组件规模见 §2.3；`services/api.ts` ≈78KB、`types/api.ts` ≈61KB、`schemas/` 用 zod 做契约校验（`main-schemas.conformance.test.ts`）。

### 5.2 样式现状（核心风险）

- **`src/index.css` 共 38 行**：`* { margin: 0; padding: 0; box-sizing: border-box }`；`body` 字体栈（system-ui 系）；`#root { min-height: 100vh }`；6 条 AntD 类名覆盖：`.ant-layout-sider { min-height: 100vh }`、`.ant-layout-header { line-height: 64px }`、`.ant-table-wrapper { overflow-x: auto }`、`.ant-card { margin-bottom: 16px }`、`.ant-form-item { margin-bottom: 16px }`、`.ant-space { gap: 8px }`。
- **内联样式**：非测试源码中 `style={{` 出现 **414 次、分布在 19 个文件**：`Analysis.tsx` 70、`DataManagement.tsx` 74、`Augmentation.tsx` 15、`Dashboard.tsx` 15、`App.tsx` 7、`DataList.tsx` 5、`VersionTimeline.tsx` 5、`ExportDialog.tsx` 4、`QualityChart.tsx` 2、`FileOptionsStatus.tsx` 2、`ResultError.tsx` 1、`AugmentForm.tsx` 14、`System.tsx`/`Quality.tsx`/`Versions.tsx`/`Settings.tsx`/`Security.tsx`/`Export.tsx`/`Multimodal.tsx` 等其余页面若干。**`className=` 出现 0 次**。大量内联值直接写死颜色/背景/间距/圆角（如 `background: '#f5f5f5'`、`color: '#999'`、`padding: 24`、`marginBottom: 16` 之类，具体值见各页面源码）。
- **后果**：内联 `style` 的特异性高于任何外部样式表（除 `!important`）；仅追加一份主题 CSS **不会**改变这些颜色与间距。主题接入 augmentor 必须同时（或分期）做：① `ConfigProvider` 主题 token（覆盖 AntD 组件）；② 把页面内联样式改为 AntD `theme.useToken()` 变量或 `var(--pct-*)`/CSS 类；③ 图表颜色从 `option` 中抽出。
- **ECharts**：`lib/echarts.ts` 按需注册 `BarChart/PieChart/RadarChart` + `GridComponent/LegendComponent/TitleComponent/TooltipComponent` + `CanvasRenderer`；`QualityChart.tsx` 中 `itemStyle: { color: '#1677ff' }` 硬编码 AntD 主色蓝；`Analysis.tsx` 也直接使用 ECharts；无主题注册（无 `echarts.registerTheme`/`setTheme` 调用）。
- **无暗色**：没有 `darkAlgorithm`、没有 `data-theme`、没有 `prefers-color-scheme` 逻辑；AntD 6 默认亮色主题即现状基线。

### 5.3 门禁/测试与体积

- CI `frontend-build`（`ai-platform-ci.yml`）：`npm ci --no-audit --no-fund` → `npm run lint`（`eslint . --max-warnings 0`）→ `npm run format:check`（`prettier --check src`）→ `npm run test:coverage`（v8，阈值 70）→ `npx tsc --noEmit` → `npm run build` → 上传 `dist` 产物。
- 本地可用但 CI 未调用：`npm run build:check`（`scripts/check-dist.mjs`：入口 JS 恰好 1 份且 ≤ 50KB；11 个页面 chunk 齐全且每个 ≤ 100KB；preload 检查）。`warnings-gate.yml` 会 `npm ci` 后运行 `node scripts/check-warnings.mjs --only rust-lints,llm-lab,augmentor-web`。
- 测试文件（约 70 个）覆盖：组件行为与可访问性（`DataList.a11y`、`AugmentForm`、`ExportDialog.flow`）、页面（`Analysis.test.tsx` ≈64KB、`System.*`、`DataManagement.*` 15 个文件等）、契约（`R503.checkpointDeleteConfirm`、`R578.augmentationLabelA11y`、`R580.dataManagementTextareaA11y`、`R582.versionsSelectA11y`、`T547.bareControlsA11y`、`T553.interactiveA11y`、`T569.labelAssociation`、`T658.rowKeyJustification`）、服务层（`services/api.*`、`main-schemas.conformance`）、错误边界与全局兜底（`App.errorBoundary`、`RouteErrorBoundary.reload`、`T626.globalErrorGuard`）。**没有任何样式/令牌契约测试**——主题接入时需新增守卫（见 §8.6）。

### 5.4 可复用页面结构（供主题 Demo 对照）

- **壳**：`Layout` + 可折叠深色 `Sider` + 64px `Header` + 24px 外边距的白色圆角 `Content`（AntD 默认亮色观感）。
- **内容模式**：`Card`/`Row`/`Col`/`Statistic`（看板）、`Table` + `Pagination`（列表）、`Form` + `Upload`（数据管理/增强）、`Tabs` + `Descriptions` 风格（质量/系统）、`Modal`/`Drawer`（导出、版本时间线）、`Progress`/`Result`/`Alert`/`Tag`/`Timeline`、ECharts 图表。
- **AI 场景素材**：`AugmentForm`/`Analysis` 的流式/处理态、`Suspense` + `Spin`、`globalErrorGuard` 的 `message`/`notification`——可为 Demo 的 `data-scene="ai"` 皮肤（思考态、shimmer、光谱进度）提供落点。

---

## 6. 三项目共性与差异矩阵

| 维度 | oa4rust | laiyipao admin | augmentor | 对共享主题的含义 |
|---|---|---|---|---|
| 框架 | Vue 3 + vue-query | Vue 3 + Element Plus | React 19 + AntD 6 | 公共层必须框架无关（CSS + JSON），组件层只能"可选薄封装" |
| 令牌载体 | 单 CSS 文件 `o2-design.css` | 单 CSS 文件 `tokens.css` + `main.css` | 无（AntD token 对象） | 公共层用 CSS 自定义属性；为 AntD 额外导出 TS/JSON 供 `ConfigProvider` |
| 命名空间 | `--canvas/--ink/--brand/...` + `--color-*` | `--lyp-*` + `--el-*` | 无 | 公共层用独立 `--pct-*`，适配器做映射，避免与现有名冲突 |
| 明暗 | 亮默认 + `data-theme="dark"` 覆盖，已有切换器 | 仅暗色，`html.dark` 写死 | 仅亮色，无切换器 | 三端状态不同：oa4rust 已有；laiyipao 需新增亮色（谨慎）；augmentor 需新增暗色（可选） |
| 主题选择器 | `[data-theme]` + `.dark` | `html.dark` | 无 | 适配器各自决定；公共 CSS 用 `[data-pct-theme]` 而非裸 `[data-theme]`，避免与 oa4rust 语义打架 |
| 组件库样式来源 | 自研 scoped CSS | Element Plus CSS 变量 + scoped CSS | AntD CSS-in-JS + 内联样式 | 三端覆盖手段完全不同：oa 改令牌别名；lyp 映射 `--el-*`；aug 走 `ConfigProvider.theme` + 内联改造 |
| 硬编码色守卫 | ratchet（白名单 + 上限） | 禁止 `.vue` 字面量 | 无（但内联里全是） | 公共主题 CSS 放外部文件，不写进任何 `.vue`/`.tsx` 的样式段 |
| 路由 | history + `/oa4rust/` | hash + `/laiyipao-admin/` | browser + `BASE_URL` | 主题包不能假设路由或 base；资源 URL 用相对/由调用方注入 |
| 命令面板 | 有 | 有 | 无 | Demo 的命令面板可直接参考两套现有实现（ARIA 结构已成型） |
| 图表 | ECharts（自研封装） | ECharts 6 | ECharts 6 + `echarts-for-react` | 公共层可导出"ECharts 主题 JSON"（由 `tokens.json` 生成），三端共用同一份色板 |
| 字体 | `Inter` 优先的系统栈 | EP 默认栈 | system-ui 栈 | 公共字体栈建议 `Inter/Geist, "PingFang SC", "Microsoft YaHei", system-ui, sans-serif`，不引 webfont（CSP 与体积） |
| 动效现状 | `--ease-out`、`--duration-fast`、`shimmer`/`ai-shimmer`、`reduced-motion` | `--lyp-motion-*`、`lyp-page-in`、`lyp-skeleton-shimmer`、`reduced-motion` | AntD 默认动效；无 reduced-motion 定制 | 公共动效令牌需与两端现有值"可映射但不相等"（lyp 的 ease 是回弹曲线，oa 是 `cubic-bezier(.16,1,.3,1)`） |
| 可访问性 | axe 门禁 + skip-link + focus-visible + 对比度契约 + 路由播报 | 同类契约（focusVisible/skipLink/textContrast/clickTargets） | 组件/页面级 a11y 单测（`*.a11y.test.tsx`），无 axe 门禁 | 特效层不得破坏 focus-visible/skip-link/对比度；`prefers-reduced-motion` 必须尊重 |
| 首屏余量 | 未量化（chunk 警告线 1000KB） | **raw 59KB / gzip 18KB**（实测 161/62 vs 预算 220/80） | 入口 ≤50KB、页面 chunk ≤100KB（check-dist，本地脚本） | 公共 CSS 必须很小且按需；增强库动态 import；不能进 laiyipao 首屏闭包 |
| 包管理 | pnpm workspace（oa4rust 内） | pnpm 独立 | npm 独立 | 公共包不能假设被 workspace link；不能新增会改三端 lockfile 的传递依赖 |

---

## 7. 共享主题接入契约（核心交付）

> 本节定义"共享主题包应提供什么、以什么方式被三端接入、边界在哪"。**这是契约，不是本次的实施**——用户满意 Demo 并批准应用后才按此落地。

### 7.1 设计原则

1. **单一真源、多层映射**：一份 `tokens.json` 生成 `tokens.css`，同时导出给 ECharts 主题与 AntD `ConfigProvider`；三端不手抄第二份色值。
2. **只加层、不改值**：三端现有受契约保护的令牌值一律不动；共享主题通过独立命名空间与适配器"叠加"，关闭即恢复。
3. **框架无关的公共层**：公共包只含 CSS、JSON/TS 常量与可选纯 JS 特效模块；**零运行时依赖**、不依赖 Vue/React/AntD/Element Plus/Tailwind。
4. **渐进增强、可降级**：所有玻璃/极光/动效都有实色与静态回退（`@supports`、`prefers-reduced-motion`、`data-pct-motion="0"`、`data-pct-material="solid"`）。
5. **隔离优先**：三项目目录、构建、锁文件、CI 互不干扰；每个项目独立开关、独立 PR、独立回滚。

### 7.2 建议的包形态（位置待队长/用户确认，当前不创建）

```text
packages/shared-pc-theme/            # 建议位置：仓库根新建独立目录（根无 workspace，不强制任何项目 link）
├─ tokens/tokens.json                # 真源：语义令牌（暗/亮两套）+ 场景覆写（oa/game/ai）+ 动效强度档位
├─ tokens/tokens.css                 # 由 tokens.json 生成：--pct-* 基础令牌 + [data-pct-theme] + [data-pct-scene]
├─ effects/effects.css               # 玻璃/极光/微交互/骨架 shimmer 等纯 CSS（@supports + reduced-motion 守卫）
├─ effects/particles.js              # 可选：Canvas 2D 粒子（纯 JS，动态 import，离屏暂停，尊重 motion 档位）
├─ adapters/oa4rust/theme.css        # 映射到 oa4rust 语义别名（仅作用域内）
├─ adapters/laiyipao/theme.css       # 映射到 --el-* 与新增 --pct-*（不动 --lyp-* 值）
├─ adapters/augmentor/theme.ts       # 导出 antdThemeConfig(theme) / echartsTheme(theme) / applyPctTheme(root, opts)
├─ charts/echarts-theme.json         # 由 tokens.json 生成的 ECharts 主题（dark/light）
└─ README.md                         # 接入步骤、开关、回滚、验收命令
```

- **不提供**公共 Vue/React 组件实现作为第一版交付；Demo 验证后若确需组件层，再在公共包之外各端薄封装（oa4rust 放进 `packages/ui` 的新目录需先解决 C9 的 `styles/` 目录断言；laiyipao 放 `src/components/`；augmentor 放 `src/components/`）。
- 公共包**不发布到 npm**（仓库内路径引用即可），避免 supplychain 审计与 lockfile 扰动。

### 7.3 令牌命名与三端映射表

公共层命名空间：`--pct-*`（PC Theme）。下表给出建议的公共语义令牌、对调研草案（`docs/design/2026-pc-theme-references.md` §7.3）的继承，以及三端**现有**令牌的映射目标（适配器只做"`--pct-x` → 现有变量/token"的绑定或反向别名，不修改现有定义）。

| 公共令牌（建议） | 草案对应（§7.3） | oa4rust 现有目标 | laiyipao 现有目标 | augmentor（AntD token）目标 |
|---|---|---|---|---|
| `--pct-bg-base` | `--bg-base` | `--canvas` / `--bg-base` | `--lyp-bg` | `colorBgLayout` |
| `--pct-bg-subtle` | `--bg-subtle` | `--surface-2` / `--bg-elevated` | `--lyp-panel-2` | `colorFillAlter` |
| `--pct-surface` | `--surface-solid` | `--surface` | `--lyp-panel` | `colorBgContainer` |
| `--pct-surface-hover` | `--surface-hover` | `--bg-hover` | `--lyp-panel-3` | `colorFillSecondary` / `controlItemBgHover` |
| `--pct-surface-elevated` | `--bg-elevated` | `--bg-elevated` / `--surface-2` | `--lyp-panel-2`（浮层）/`--lyp-panel-3` | `colorBgElevated` |
| `--pct-glass-bg` / `-strong` | `--surface-glass` / `-strong` | `--glass-bg` / `--bg-glass` / `--ai-glass-bg` | `--lyp-glass-bg` | 新增（AntD 无对应，用 `colorBgElevated` 半透明近似） |
| `--pct-glass-border` / `--pct-glass-blur` | — | `--glass-border` / `--glass-blur` | `--lyp-glass-border` / `--lyp-glass-blur` | 新增 |
| `--pct-border-hairline` | `--border-hairline` | `--hairline` / `--border-subtle` | `--lyp-border-soft` / `--lyp-border` | `colorBorder` / `colorBorderSecondary` |
| `--pct-border-strong` | `--border-strong` | `--hairline`（加深） | `--lyp-border` | `colorBorder` |
| `--pct-text-primary` | `--text-primary` | `--ink` / `--text-primary` | `--lyp-text` | `colorText` |
| `--pct-text-secondary` | `--text-secondary` | `--ink-secondary` / `--text-secondary` | `--lyp-text-2` | `colorTextSecondary` |
| `--pct-text-tertiary` | `--text-tertiary` | `--ink-muted` | `--lyp-muted` | `colorTextTertiary` |
| `--pct-text-disabled` | `--text-disabled` | `--ink-muted`（降透明） | `--lyp-dim` | `colorTextDisabled` |
| `--pct-accent` | `--accent` | `--brand` / `--color-primary` / `--o2-primary` | `--lyp-accent` | `colorPrimary` |
| `--pct-accent-strong` | `--accent-hover` | `--brand-strong` / `--color-accent` | `--lyp-accent-2` | `colorPrimaryHover` / `colorPrimaryActive` |
| `--pct-accent-soft` | `--glow-accent`（弱化） | `--brand-soft` / `--color-primary-soft` | `--lyp-accent-soft` | `colorPrimaryBg` |
| `--pct-accent-2` / `-3` / `-4` | `--accent-2/3/4`（光谱紫/青/品红） | 新增（`--ai-indigo`/`--ai-cyan` 近似） | `--lyp-ai-accent` / `--lyp-info` 近似；五元素 `--el-*` 保留为游戏场景专属 | 新增（供图表与 AI 场景） |
| `--pct-on-accent` | — | `--on-brand` | `--lyp-on-accent` | `colorTextLightSolid` |
| `--pct-success` / `warning` / `danger` / `info` | `--success` 等 | `--success`/`--color-warning`/`--danger`/`--color-error`/`--color-info` | `--lyp-success`/`--lyp-warning`/`--lyp-danger`/`--lyp-info` | `colorSuccess`/`colorWarning`/`colorError`/`colorInfo` |
| `--pct-focus-ring` | `--focus-ring` | 现有 `:focus-visible` 令牌 | 现有 `--lyp-info-focus` 等 | `colorPrimaryBorder`（近似） |
| `--pct-scrim` | `--scrim` | `--overlay` | `--lyp-overlay` | `colorBgMask` |
| `--pct-chart-1..6` | `--chart-1…6` | 由 `tokens.json` 生成给 ECharts | 同左 | 同左（`echarts-theme.json`） |
| `--pct-radius-xs/sm/md/lg/xl/full` | `--radius-*` | `--radius-sm/md/lg`（+`--radius-card 16px`） | `--lyp-radius-sm 8px` / `--lyp-radius 10px` | `borderRadius`（AntD 默认 6）/`borderRadiusLG`/`borderRadiusSM` |
| `--pct-space-1..8` | 4 基数间距 | `--space-1..6` | `--lyp-gap-*` | AntD `padding`/`margin` 派生 |
| `--pct-font-sans` / `--pct-font-mono` | `--font-sans` 等 | `--font-sans` / `--font-family-sans` | Element Plus 默认（可用 `--el-font-family` 覆盖） | `fontFamily` / `fontFamilyCode` |
| `--pct-duration-fast/base/slow` + `--pct-ease` | 动效令牌 | `--duration-fast`/`--ease-out` | `--lyp-motion-fast/base/slow`/`--lyp-motion-ease` | `motionDurationFast/Mid/Slow` + 自定义 easing |
| `--pct-z-dropdown/sticky/modal/toast` | — | `z-index` 令牌（100/200/1000/1100） | `--lyp-z-popover/command/toast` | `zIndexPopupBase` 派生 |

**约束**：上表只用于"公共层 → 现有层"的映射；**不允许反向修改现有令牌的值**。当草案色值与现有值冲突（例如草案 `--accent #5B8CFF` vs oa4rust `--brand #4f46e5` / laiyipao `--lyp-accent #ff6b35` / AntD `#1677ff`），由**场景皮肤**（`data-pct-scene="oa|game|ai"`）给出"主题观感"的差异，而非替换各项目语义色；若用户希望三端最终收敛到同一套主色，必须作为独立的"令牌值变更"评审，逐项更新并同步 oa4rust 对比度契约、laiyipao 双端契约（含 miniapp）与 AntD 主题。

### 7.4 主题状态与 DOM 协议

| 项 | 契约 |
|---|---|
| 根属性 | `<html data-pct-theme="dark\|light" data-pct-scene="oa\|game\|ai" data-pct-motion="0\|1\|2\|3" data-pct-material="glass\|solid">`；缺省即"未启用共享主题"，公共 CSS 所有规则都以 `:root[data-pct-theme]` 为前缀 |
| 与现有属性的关系 | oa4rust 复用其 `data-theme="dark\|light"`（同一含义，可并存；适配器用 `:root[data-pct-theme]` 限定作用域，不覆盖 `o2-design.css` 的 `[data-theme]` 规则）；laiyipao 保留 `html.dark` 作为 Element Plus 暗色开关（亮色时移除 `class="dark"` 并加载 EP 亮色基线，属新增能力）；augmentor 新增 `data-pct-theme`，默认不设 = 现状亮色 |
| 状态归属 | 各项目自己的 provider 持有状态：oa4rust 扩展 `createThemeProvider`（或并列 `pctThemeProvider`）；laiyipao 新增 `src/composables/useTheme.ts`（独立 `localStorage` key）；augmentor 新增 `src/theme/ThemeProvider.tsx`（React context）。公共包只暴露无状态函数 `applyPctTheme(root, options)` 与 `readPctTheme(root)` |
| 持久化 key | 公共约定 `pct-theme`（JSON：`{theme, scene, motion, material}`）；oa4rust 既有 key 不动，只追加/合并 `motion`/`material` 字段 |
| 初始防闪 | 在各项目 `index.html` 的内联脚本（或入口最早处）读取存储并设置根属性；laiyipao 需同步 CSP 评估（`script-src 'self'` 不允许内联脚本 → 改为入口 `main.ts` 最早执行，接受一帧过渡） |
| 系统偏好 | `prefers-color-scheme` 仅作为"用户未显式选择"时的默认；`prefers-reduced-motion: reduce` 强制等价 `data-pct-motion="0"`（由 CSS `@media` 与 JS 双重保障） |

### 7.5 三端适配器契约

#### A. oa4rust（`adapters/oa4rust/theme.css` + 可选 TS）

- **接入点**：`apps/desktop/src/main.ts` 在 `import './styles/o2-design.css'` 之后追加一行 `import '@shared/pc-theme/adapters/oa4rust/theme.css'`（或复制到 `packages/ui/src/theme/pct/` 再由 main 引入——注意**不能**放进 `apps/desktop/src/styles/`）。`index.html` 的 `<html>` 加 `data-pct-theme`/`data-pct-scene="oa"`。
- **允许做的事**：在 `:root[data-pct-theme]` 作用域内定义 `--pct-*`；为 `o2-*` 之外的公共类（`.pct-glass`、`.pct-aurora`、`.pct-shimmer` 等）提供样式；把 `--pct-*` 反向别名到 oa4rust 已有语义变量（如 `--pct-bg-base: var(--canvas)`），使公共特效层直接消费 oa4rust 令牌——这样明暗切换仍由 oa4rust 的 `data-theme` 驱动。
- **禁止**：新增文件到 `apps/desktop/src/styles/`（C9）；在 `o2-design.css` 中改值或新增 `.btn-primary` 规则（R501）；往 `.vue`/`.css` 写硬编码 HEX/px（ratchet）；引入 UnoCSS（C9 断言 Vite 无 unocss）或让 `main.ts` 出现 `naive-ui`；改动 `packages/ui/src/theme/*.css`（对比度契约读数）。
- **若需要扩展 `o2-design.css`**（例如新增 `--pct-*` 映射别名）：必须先由人工评审 C9 测试的"目录仅一个文件"断言与 ratchet 上限，并作为独立变更；默认方案是**完全不碰** `o2-design.css`。
- **门禁**：`pnpm test`、`pnpm test:a11y`、`pnpm test:coverage`、`pnpm typecheck`、`pnpm build`、`pnpm lint`（biome，含 `css.parser.tailwindDirectives`）；新增守卫建议：`packages/ui` 或 desktop `utils/` 下新增 `pctTheme.contract.test.ts`（不改既有契约文件）。

#### B. laiyipao admin（`adapters/laiyipao/theme.css`）

- **接入点**：`src/styles/main.css` 末尾（或 `main.ts` 在 `./styles/main.css` 之后）`@import` 适配器；`index.html` 的 `<html>` 在 `class="dark"` 旁加 `data-pct-theme="dark" data-pct-scene="game"`。
- **允许做的事**：在 `:root[data-pct-theme]` 内定义 `--pct-*` 并反向别名到 `--lyp-*`（暗色）或新增的亮色 `--pct-*`；只覆盖 `--el-*` 中**未被 `designTokens.contract` 直接读取的**派生变量（该契约读取的是 `--lyp-*`、`--el-fire/ice/lightning/corrosion/kinetic` 及其 `-soft/-ink`、`--lyp-glass-*`、`--lyp-motion-*`，这些一律不得改）；提供 `.pct-*` 公共类。
- **亮色主题（新增面）**：laiyipao 现状是"暗色唯一 + `html.dark` 写死 + EP 暗色变量仅在 `html.dark` 生效"。若要做亮色，必须：① 在 `tokens.css` **之外**定义亮色 `--pct-*` 映射（不改 `--lyp-*` 暗色值，避免打破双端契约）；② 移除 `html.dark` 时引入 Element Plus 亮色基线（`element-plus/theme-chalk/index.css` 的亮色变量或等价映射），并为 `--el-*` 写亮色派生；③ 为所有 `.vue` scoped 样式中直接使用 `--lyp-*` 的地方提供亮色下的等价覆盖（这些 scoped 样式读的是暗色令牌，不会自动变亮）——工作量最大，建议作为独立里程碑，首期只做暗色精修 + 场景皮肤。
- **禁止**：修改 `src/styles/tokens.css` 的任何值或版本常量；在 `.vue` 的 `<style>` 中写颜色字面量（hardcodedColors 契约）；引入 tailwind/unocss 或任何会进首屏闭包的 CSS/字体/动画库（首屏余量 raw ≈59KB / gzip ≈18KB）；外链字体/远程 CSS（CSP `style-src 'self'`、`font-src 'self' data:`）；内联 `<script>`（`script-src 'self'`）。
- **门禁**：`pnpm type-check`、`pnpm lint`、`pnpm test`、`pnpm test:coverage`、`pnpm build`、`pnpm size:check`；新增守卫建议：`tests/pctTheme.contract.test.ts`（校验公共 CSS 体积、只允许出现 `--pct-*`/`.pct-*` 前缀、不改 `--lyp-*` 值）。

#### C. augmentor web（`adapters/augmentor/theme.ts` + 可选的 `pct.css`）

- **接入点**：`src/main.tsx` 的 `<ConfigProvider theme={antdThemeConfig(mode)}>`；`src/index.css` 末尾 `@import` 公共 CSS（或由 `main.tsx` 导入）；`ThemeProvider` 在 `document.documentElement` 上设 `data-pct-theme`/`data-pct-scene="ai"`。
- **允许做的事**：通过 AntD `ConfigProvider.theme` 的 seed/alias token（`colorPrimary`、`colorBgLayout`、`colorBgContainer`、`colorBgElevated`、`colorText`、`colorBorder`、`borderRadius`、`fontFamily`、`motion*` 等）把公共令牌映射进 AntD（AntD 6 是否开启 `cssVar`/`zeroRuntime` 以所装 `6.7.4` 实际 API 为准，需在接入时验证，不预设）；在 `index.css` 中把现有 6 条 `.ant-*` 覆盖改为引用 `--pct-*`；逐步把 `App.tsx` 及页面中的内联颜色/间距替换为 `theme.useToken()` 或 CSS 变量；注册 ECharts 主题（`echarts.registerTheme('pct-dark'|'pct-light', echartsTheme)`）并在 `QualityChart.tsx`、`Analysis.tsx` 等把 `itemStyle.color` 等硬编码色改为主题色或 `getComputedStyle` 读 `--pct-chart-*`。
- **风险边界**：**只加 `ConfigProvider.theme` 不改内联样式** → 页面主体（414 处内联）不变；**只改 CSS 不改内联** → 同样不变；**只做暗色** → 需为 `index.css` 的 `* { margin:0;padding:0 }` 等全局规则确认不与公共层冲突（公共层不得再写全局 reset）。建议分三步：Step 1 `ConfigProvider` 主题 + `index.css` 引入 + 壳层（App.tsx 7 处内联）改造；Step 2 按页面替换内联样式（先 `App.tsx`/`Dashboard.tsx`/`Augmentation.tsx`，再 `DataManagement.tsx`/`Analysis.tsx` 两个大文件）；Step 3 ECharts 主题与暗色。
- **禁止**：引入 Vue 运行时或任何框架依赖到公共包；改动 `vite.config.ts` 的 `manualChunks` 分组顺序（icons 必须先于 antd 通配，否则 antd-vendor 超 1200KB）；让主题库进入口 chunk 超过 50KB 或任一页面 chunk 超过 100KB（`check-dist`，建议同时把 `build:check` 接入 CI 或本地验收）；破坏 `eslint . --max-warnings 0` 与 `prettier --check src`。
- **门禁**：`npm run lint`、`npm run format:check`、`npm run test:coverage`、`npx tsc --noEmit`、`npm run build`、建议追加 `npm run build:check`；新增守卫建议：`src/theme/pctTheme.contract.test.ts`（`ConfigProvider` 必传 theme、`index.css` 只允许 `--pct-*` 前缀的新规则、`QualityChart` 无硬编码 hex）。

### 7.6 加载顺序契约（每项目必须遵守）

| 项目 | 顺序（从先到后） |
|---|---|
| oa4rust | `@oa4rust/ui` 副作用 → `o2-design.css`（现有令牌与 base）→ 组件 scoped 样式 → **公共 `tokens.css` + `effects.css` → `adapters/oa4rust/theme.css`**（仅 `:root[data-pct-theme]` 作用域） |
| laiyipao | `element-plus/theme-chalk/dark/css-vars.css` → `./styles/main.css`（内含 `@import './tokens.css'`）→ **公共 `tokens.css` + `effects.css` → `adapters/laiyipao/theme.css`** |
| augmentor | `ConfigProvider theme`（AntD 运行时）→ `index.css`（现有 38 行）→ **公共 `tokens.css` + `effects.css`**；页面级内联样式逐步替换为 token |

### 7.7 验收与回归门禁（批准接入后每项目必跑）

- **oa4rust**：`pnpm lint`（biome）、`pnpm typecheck`、`pnpm test`（含全部 `*.contract.test.ts` 与 `*.ratchet.contract.test.ts`）、`pnpm test:a11y`、`pnpm test:coverage`、`pnpm build`、`pnpm test:e2e:mocked`（壳层相关）。
- **laiyipao**：`pnpm type-check`、`pnpm lint`、`pnpm test`、`pnpm test:coverage`、`pnpm build`、`pnpm size:check`。
- **augmentor**：`npm run lint`、`npm run format:check`、`npm run test:coverage`、`npx tsc --noEmit`、`npm run build`、`npm run build:check`（建议接入 CI）。
- **公共层自检**（新增）：`tokens.json` 与 `tokens.css` 一致性；暗/亮两套在真实合成背景上的对比度计算（正文 ≥4.5:1、大字/控件/焦点 ≥3:1、玻璃最坏底 ≥4.5:1）；公共 CSS 体积预算（建议 gzip ≤ 8KB/端，具体按 laiyipao 首屏余量反推）；所有选择器前缀白名单（只允许 `:root[data-pct-*]`、`.pct-*`、`@keyframes pct-*`）。

---

## 8. 迁移风险登记表

> 严重度：**阻断**＝不改就必红/必坏；**高**＝大概率返工或体验事故；**中**＝需专门步骤；**低**＝记录备查。

| ID | 风险 | 项目 | 严重度 | 说明与证据 | 缓解 |
|---|---|---|---|---|---|
| R1 | 新增 CSS 文件到 `apps/desktop/src/styles/` 触发 C9 红 | oa4rust | 阻断 | C9 断言该目录 `readdirSync` 恰好 `['o2-design.css']` | 公共包与适配器放在 `apps/desktop/src/styles/` 之外（如 `packages/shared-pc-theme/` 或 `packages/ui/src/theme/pct/`），由 `main.ts` 单独 import |
| R2 | 往 desktop `.vue/.css` 写 HEX 或 px 触发 ratchet 红 | oa4rust | 阻断 | `designTokens.ratchet.contract.test.ts` 白名单 + 每文件 px 上限 | 新主题样式只写外部 `.css`，用 `var(--pct-*)`/相对单位；`.vue` 内不改样式 |
| R3 | 改 `o2-design.css` 的令牌值/新增 `.btn-primary` 规则触发对比度与 R501 契约红 | oa4rust | 阻断 | `R501` 要求 `.btn-primary` 恰好 1 条；`R490`/`semantic*`/`textContrast` 基于 `dark.css` 精确值 | 不改 `o2-design.css`；适配器只在 `[data-pct-theme]` 作用域内绑定 `--pct-*: var(--canvas)` 等反向别名 |
| R4 | 改 `packages/ui/src/theme/*.css` 会打红 oa4rust 对比度测试却不影响产物 | oa4rust | 高 | 这些文件已不进 desktop 构建，仅作测试参照 | 明确列为"只读基线"，公共主题不引用、不修改 |
| R5 | 在 oa4rust 引入 UnoCSS / motion-v / naive-ui 等触发 C9 或 `main.test.ts` 红 | oa4rust | 阻断 | C9 断言 Vite 无 unocss、`manualChunks` 无 naive-ui；`main.test.ts` 禁止 Naive UI | 公共包零依赖；增强库若要引入需单独评审并更新契约（不建议首期） |
| R6 | 修改 `tokens.css` 值或版本号打红双端令牌契约（含 miniapp） | laiyipao | 阻断 | `designTokens.contract.test.ts` 读取 admin 与 `laiyipao/miniapp/src/styles/tokens.css` 成对校验版本/五元素/对比度/动效 | 不改 `tokens.css`；亮色/新观感全部走新增 `--pct-*` 与 `--el-*` 派生层 |
| R7 | `.vue` 的 `<style>` 写颜色字面量触发 hardcodedColors 红 | laiyipao | 阻断 | `hardcodedColors.contract.test.ts` 扫描 `src/**/*.vue` 的 `<style>` | 公共主题只写外部 `.css`；新组件样式用 `var(--pct-*)` |
| R8 | 亮色主题与 Element Plus 暗色基线冲突 | laiyipao | 高 | `index.html` 写死 `class="dark"`；EP 暗色变量只在 `html.dark` 生效；18 个 scoped 样式直接消费暗色 `--lyp-*` | 首期只做暗色精修 + 场景皮肤；亮色作为独立里程碑，需同时处理 EP 亮色基线与 scoped 样式的令牌映射 |
| R9 | CSP 拦截外链字体/样式/内联脚本 | laiyipao | 高 | `style-src 'self' 'unsafe-inline'; font-src 'self' data:; script-src 'self'` | 公共主题不引远程资源、不内联脚本；字体走系统栈/自托管子集（若做需评估体积）；防闪脚本改为入口最早执行 |
| R10 | 首屏预算超限 | laiyipao | 高 | `size-report.mjs` 预算 raw 220KB / gzip 80KB，实测 161 / 62KB → 余量约 59KB / 18KB；公共 CSS 若被 `main.css` 静态 `@import` 会进首屏 | 公共 tokens/effects 拆文件：仅 tokens（≈2–4KB gzip）进首屏；effects 与粒子按需/动态；验收跑 `pnpm size:check` |
| R11 | augmentor 内联样式压过样式表，主题"加了但没变" | augmentor | 阻断 | 414 处 `style={{...}}`、0 处 `className`；内联优先级最高 | 分期改造：先 `ConfigProvider` + 壳层 7 处，再逐页替换内联为 `theme.useToken()`/`var(--pct-*)`；每页替换后跑该页测试与 `build:check` |
| R12 | AntD 6 主题与自定义 CSS 双轨、`cssVar`/`zeroRuntime` API 需按 6.7.4 实测 | augmentor | 中 | 目前只有 `ConfigProvider locale`，`theme.useToken()` 仅 1 处；AntD 6 新特性未在本仓验证 | 先做 `ConfigProvider.theme` seed/alias 映射并实测；不在文档中预设 API 行为；必要时用 `theme.useToken()` 派生 CSS 变量 |
| R13 | ECharts 颜色硬编码在 option，主题切换不同步 | augmentor / oa4rust / laiyipao | 中 | `QualityChart.tsx` 的 `itemStyle.color: '#1677ff'`；`Analysis.tsx` 直接写 option；oa4rust `EChartsView.vue` 白名单色 `#64748b`；laiyipao 有 `DashboardView.chartTokens.test.ts` | 公共包生成 `echarts-theme.json`；三端注册主题并 `setTheme`；augmentor 改 `itemStyle.color` 为读取主题变量；不引入第二套图表库 |
| R14 | 全局 reset / 选择器泄漏 | 三端 | 中 | augmentor `index.css` 有 `* { margin:0;padding:0 }`；oa4rust 有 `@layer base`；laiyipao 有 EP 全局样式 | 公共 CSS 不写全局 reset；所有规则限定 `:root[data-pct-*]` / `.pct-*`；类名统一 `pct-` 前缀；用 `:where()` 降特异性 |
| R15 | 公共包依赖/锁文件扰动三项目 | 三端 | 中 | 根无 workspace；oa4rust、laiyipao 用 pnpm lock（CI `--frozen-lockfile`），augmentor 用 npm lock（`npm ci`）；`supplychain-security.yml` 会审计锁文件 | 公共包零运行时依赖、不发布 npm、不做 workspace 链接；以仓库相对路径或复制方式接入；不新增三端 `dependencies`（若要新增，需同步更新各自 lockfile 并过 supplychain 审计） |
| R16 | 无障碍回退（对比度/reduced-motion/focus/skip-link） | 三端 | 高 | 三端均有既有 a11y 契约/测试；玻璃上的文字在真实合成背景上可能不达标 | 公共层内置降级（`prefers-reduced-motion`、`data-pct-motion="0"`、`data-pct-material="solid"`）；对比度脚本按"最坏合成底"校验；不覆盖 `:focus-visible` 全局规则；保留 skip-link 与路由播报 |
| R17 | 字体/首屏 CLS | 三端 | 中 | 无 webfont 现状；laiyipao CSP 禁止外链；oa4rust `Inter` 仅本机命中 | 公共字体栈只用系统字体 + 可选自托管子集（拉丁/数字）；中文字体不全量加载；如需品牌字仅 Demo 子集化 |
| R18 | 主题观感与项目品牌色冲突（尤其 laiyipao 橙色 vs 草案蓝色） | 三端 | 中 | 草案 `--accent #5B8CFF`；oa4rust `--brand #4f46e5`；laiyipao `--lyp-accent #ff6b35`；AntD `#1677ff` | 用 `data-pct-scene` 做场景表情：公共结构/材质/动效统一，主色由各端既有语义色驱动；若用户要求统一主色，按"令牌值变更"独立评审 |
| R19 | 三项目 Vite/TS/Node 小版本不同步 | 三端 | 低 | oa4rust Vite 声明 `^8.3.5`（workspace overrides 顶到 8.3.7）、laiyipao `^8.4.1`、augmentor `^8.4.5`；TS 5.9 vs 6.0；Node 均 22 | 公共包只用标准 CSS/ESM/JSON，不依赖任何构建器插件；不共享 `vite.config`/`tsconfig` |
| R20 | 文档目录约定冲突 | 仓库 | 低 | `docs/STRUCTURE.md` 只列 `projects/shared/work/site`；本任务输出在 `docs/design/`（该目录当前仅调研文档与本文件） | 收口时由队长决定：补进 `STRUCTURE.md`，或批准后迁至 `docs/work/cross/plans/`（计划/方案类）并在 `docs/design/` 留索引 |
| R21 | 既有低严重度缺陷被主题改动放大 | laiyipao | 低 | `--lyp-text-1` 在 `DashboardView.vue` 引用 7 次但未定义 | 不在主题接入 PR 中顺手改；单列小修（改 `--lyp-text` 并同步双端契约检查） |

---

## 9. 隔离策略（三目录互不干扰）

### 9.1 物理隔离

- **主题源码**放在仓库根新建的独立目录（建议 `packages/shared-pc-theme/`；若队长希望更轻量，可先放 `docs/design/shared-pc-theme/` 仅作为示例/Demo 资产，批准后再升级为正式包目录）。**不放进** `oa4rust/frontend/apps/desktop/src/styles/`、**不放进** `laiyipao/admin/src/styles/`、**不替换** `augmentor/web/src/index.css`。
- **用户批准前**：三项目零改动；Demo 是独立可交互示例（本地静态页/独立 Vite 工程均可），不依赖三项目任何构建产物。
- **批准后**：每个项目一个独立 PR/独立提交，各自只包含：① 公共主题包（仓库共享目录，只读引用或按版本复制）；② 该项目的适配器；③ 该项目的入口一行 import + 根属性；④ 该项目的开关与新增守卫测试；⑤ README 接入说明。三项目 PR 互不阻塞、可独立回滚。

### 9.2 命名空间与选择器隔离

| 层 | 规则 |
|---|---|
| CSS 变量 | 公共层只定义 `--pct-*`；适配器只做 `--pct-x: var(现有变量)` 或 `现有变量` 的只读消费；绝不重新定义 `--lyp-*`、`--el-*`、`--canvas/--brand/...`、`--color-*`、`--ai-*` |
| 类名 | 公共类一律 `.pct-` 前缀（`.pct-glass`、`.pct-aurora`、`.pct-shimmer`、`.pct-stat-card`、`.pct-command-palette` 等）；不定义 `.card`/`.btn`/`.glass` 等通用名；不覆盖 `.el-*`/`.ant-*`（对 AntD/EP 只通过官方变量/token 或适配器内显式、带作用域的最小覆盖） |
| 选择器 | 全部以 `:root[data-pct-theme]` 或 `[data-pct-scene="…"]` 限定；禁止裸 `*`、`body`、`html` 全局规则（必要的 `body` 级属性只放在适配器并带 `:root[data-pct-theme]` 前缀）；用 `:where()` 降特异性；`@keyframes` 前缀 `pct-` |
| 属性 | `data-pct-theme`、`data-pct-scene`、`data-pct-motion`、`data-pct-material`；不新增/不改写 `data-theme`、`html.dark` 的现有语义 |
| 资源 | 图片/SVG 内联为 data URI 或公共包内相对资源；不引用三项目静态目录、不引外链 |

### 9.3 构建与依赖隔离

- 公共包**零运行时依赖**（`dependencies: {}`）；可选增强（Canvas 粒子、视图过渡）以独立纯 JS 文件存在，由使用方 `import()` 动态加载；不要求三端安装任何新包。
- 不改三项目 `vite.config.*`、`tsconfig*.json`、`package.json` 的 `dependencies`/`devDependencies`（如需新增，独立评审并同步 lockfile 与 supplychain 审计）。
- 不在 oa4rust 引入 UnoCSS/Tailwind 之外的新 CSS 框架；不在 laiyipao 引入 Tailwind/UnoCSS；不在 augmentor 引入 Vue；不在任何一端引入第二套图表库。
- 三项目仍各自构建、各自产物目录、各自 CI job；公共包没有构建步骤（CSS/JSON 直接可用，TS 适配器由各端自己编译）。

### 9.4 运行与回滚隔离

- 每个项目一个**独立开关**（建议优先级：`localStorage pct-theme` 显式值 > 构建期环境变量（如 `VITE_PCT_THEME=1`）> 默认关闭）。开关关闭时根属性不设、公共 CSS 因作用域限定不生效、适配器不注册任何全局副作用 → 视觉与现状逐像素一致。
- 回滚 = 删除入口那一行 import + 根属性 + 开关，无需数据迁移；公共包与其它项目不受影响。
- 三项目的主题状态互不共享（不共用 localStorage key 前缀以外的任何东西；oa4rust 既有 key 保留）。

### 9.5 CI 隔离

- **不改**任何既有守卫/契约测试文件；每个项目新增自己的 `pctTheme.contract.test.ts`（放在各项目已有测试目录下，遵循其 vitest 配置的 `include` 规则：oa4rust 根 vitest 认 `**/*.test.ts`；laiyipao `tests/**/*.test.ts`；augmentor `src/**/*.{test,spec}.{ts,tsx}`）。
- 新增守卫的最小断言集：① 公共 CSS 选择器前缀白名单；② 公共 CSS gzip 体积上限；③ 现有受保护令牌文件（`o2-design.css`、`tokens.css`、`index.css`）哈希/内容未变或仅允许白名单追加；④ `tokens.json` 与 `tokens.css` 同步；⑤ 暗/亮对比度计算（与各项目现有对比度测试同口径）。

---

## 10. 可复用页面结构清单（Demo 应覆盖的最小集合）

| # | 结构 | 参考来源 | Demo 验证点 |
|---|---|---|---|
| 1 | 应用壳（侧栏 + 顶栏 + 内容区 + 移动底栏） | oa4rust `AppShell.vue`（240/64/56px、标签页、面包屑）；laiyipao `AdminLayout.vue`（216px）；augmentor `App.tsx` | 玻璃/材质只用于导航层与浮层；明暗切换不闪；侧栏折叠过渡；`prefers-reduced-motion` 下静止 |
| 2 | 命令面板 | oa4rust `AppShell.vue` 命令面板；laiyipao `AdminLayout.vue` 命令面板（`role=listbox`） | 毛玻璃 backdrop、键盘可达、焦点环、`aria-modal`、Esc 关闭 |
| 3 | KPI / 统计卡 | laiyipao `.kpi-strip`/`.kpi-label`/`.kpi-value`/`.kpi-sub`；augmentor `Statistic`/`Card` | 数字动效克制、不重播（轮询更新）；暗/亮对比度 |
| 4 | 数据表格 + 工具栏 + 分页 + 状态 | oa4rust `DataTable`/`AsyncState`/`EmptyState`；laiyipao `.toolbar`/`.table-scroll`；augmentor `Table`/`Pagination` | 行 hover/选中、骨架 shimmer、空/错/载三态、滚动条、表头粘性 |
| 5 | 表单 / 对话框 / 抽屉 | oa4rust `FormDialog`/`o2-drawer`；laiyipao EP `el-dialog`；augmentor `Modal`/`Form`/`Upload` | 输入聚焦环、校验错误色（对比度 ≥4.5:1）、抽屉进出场（非逐帧 blur） |
| 6 | 图表（ECharts 主题） | augmentor `QualityChart.tsx`（柱状 + 雷达）；laiyipao Dashboard；oa4rust `EChartsView.vue` | 暗/亮两套 `echarts-theme.json` 同步切换；色板 `--pct-chart-1..6`；不重播动画 |
| 7 | 登录 / Hero（极光时刻） | oa4rust `LoginScreen.vue`；laiyipao `LoginView.vue`（`--lyp-login-glow`） | 极光渐变/光带只用 CSS（径向渐变 + blur），一次性入场，L2 强度上限 |
| 8 | AI 场景（思考态 / shimmer / 流式） | oa4rust `--ai-*` 令牌与 `ai-shimmer`；laiyipao `AiInsightCard.vue` + `--lyp-ai-*`；augmentor `Spin`/`Progress` | 思考粒子/光谱进度可暂停、离屏停；流式不引发布局抖动；`data-pct-motion` 分级 |
| 9 | 游戏场景（稀有度 / 五元素 / 庆祝） | laiyipao `--el-fire/ice/lightning/corrosion/kinetic` 及 `-soft/-ink`；R16/R18/R20 反应链组件 | 庆祝 confetti 可关；稀有度光晕；配置表单区强制 L1 |
| 10 | 文档 / 长阅读 | laiyipao `WikiView.vue` | 阅读进度、目录高亮、正文对比度、无持续动画 |
| 11 | 降级与设置面板 | —（Demo 自带） | 主题（dark/light）、场景（oa/game/ai）、动效强度（L0–L3）、材质（glass/solid）、`prefers-reduced-motion` 联动、对比度自检读数 |

---

## 11. 开放问题与下一步建议

| # | 问题 | 建议 | 需谁决定 |
|---|---|---|---|
| Q1 | 共享主题包放在哪里、叫什么？ | 建议 `packages/shared-pc-theme/`（仓库根独立目录、零依赖、不发布）；Demo 阶段可先放 `docs/design/` 下独立工程 | 队长 / 用户 |
| Q2 | 是否给 laiyipao 做亮色？ | 首期不做：只做暗色精修 + `data-pct-scene="game"` 皮肤；亮色单列里程碑（需同时改 EP 亮色基线与 18 个 scoped 样式映射，且不动 `--lyp-*` 值） | 用户（产品取舍） |
| Q3 | augmentor 的 414 处内联样式是否纳入改造？ | 纳入，但分三步（`ConfigProvider` + 壳 → 页面 → 图表/暗色）；否则主题在 augmentor 上只会影响 AntD 组件外壳，页面主体不变 | 队长 / 用户 |
| Q4 | 是否允许为接入修改既有契约测试（C9 的 `styles/` 目录断言、ratchet 上限、laiyipao 双端令牌契约）？ | 默认**不允许**；全部用"加层"方案满足。若确有必须改动，单列评审并同步 miniapp | 用户 / 队长 |
| Q5 | 三端主色是否最终统一？ | 建议"结构/材质/动效统一，主色由各端既有语义色驱动（`data-pct-scene` 表情不同）"；统一主色按"令牌值变更"独立评审（会触及 oa4rust 对比度契约与 laiyipao 双端契约） | 用户 |
| Q6 | 动效强度默认档位？ | 建议默认 L1（oa）、L1 且表单区强制 L1（game）、L1 可开 L2/L3（ai）；L0 跟随 `prefers-reduced-motion` | 用户 / Demo 实测 |
| Q7 | `docs/design/` 的目录归属？ | 收口时由队长补进 `docs/STRUCTURE.md`（或批准后迁 `docs/work/cross/plans/`） | 队长 |
| Q8 | augmentor `build:check` 是否接入 CI？ | 建议接入（当前仅本地脚本），以便主题接入时守住入口 ≤50KB / 页面 ≤100KB | 队长 / augmentor 维护者 |

**下一步（衔接后续任务）**：以本契约为约束，先产出独立可交互 Demo（覆盖 §10 的 11 类结构与 §7.3 令牌草案的实测对比度），由用户验收后再按 §7.5 的三个适配器分期落地；每期先跑对应项目的既有门禁与新增守卫。

---

## 附录 A：证据索引（仓库相对路径）

| 主题 | 文件 |
|---|---|
| oa4rust 令牌与组件类 | `oa4rust/frontend/apps/desktop/src/styles/o2-design.css` |
| oa4rust 入口与路由 | `oa4rust/frontend/apps/desktop/src/main.ts`、`oa4rust/frontend/apps/desktop/index.html`、`oa4rust/frontend/apps/desktop/vite.config.ts`、`oa4rust/frontend/apps/desktop/package.json` |
| oa4rust 主题 Provider | `oa4rust/frontend/packages/sdk/src/theme.ts`、`oa4rust/frontend/packages/ui/src/components/AppShell.vue` |
| oa4rust 遗留主题 | `oa4rust/frontend/packages/ui/src/theme/{dark,tokens,ai-tokens,button,table,list,modern}.css`、`oa4rust/frontend/packages/ui/src/unocss.config.ts` |
| oa4rust 契约/棘轮 | `oa4rust/frontend/apps/desktop/src/contracts/C9.designSystemConvergence.contract.test.ts`、`oa4rust/frontend/apps/desktop/src/contracts/designTokens.ratchet.contract.test.ts`、`oa4rust/frontend/apps/desktop/src/utils/{aiDesignTokens,reducedMotion,skipLink}.contract.test.ts`、`oa4rust/frontend/apps/desktop/src/views/{R501.recyclePrimaryContrast,R508.calendarBorderFix}.contract.test.ts`、`oa4rust/tests/a11y/pages.a11y.test.ts` |
| oa4rust 根配置/CI | `oa4rust/package.json`、`oa4rust/vitest.config.ts`、`oa4rust/biome.json`、`oa4rust/pnpm-workspace.yaml`、`.github/workflows/oa4rust-web.yml` |
| laiyipao 令牌/全局样式 | `laiyipao/admin/src/styles/tokens.css`、`laiyipao/admin/src/styles/main.css`、`laiyipao/miniapp/src/styles/tokens.css`（对照） |
| laiyipao 入口/布局/路由 | `laiyipao/admin/index.html`、`laiyipao/admin/src/main.ts`、`laiyipao/admin/src/App.vue`、`laiyipao/admin/src/layouts/AdminLayout.vue`、`laiyipao/admin/src/router/index.ts`、`laiyipao/admin/vite.config.ts`、`laiyipao/admin/package.json` |
| laiyipao 契约/预算 | `laiyipao/admin/tests/designTokens.contract.test.ts`、`laiyipao/admin/tests/hardcodedColors.contract.test.ts`、`laiyipao/admin/tests/bundle_size.test.ts`、`laiyipao/admin/tests/csp_meta.test.ts`、`laiyipao/admin/vitest.config.ts`、`laiyipao/admin/scripts/size-report.mjs` |
| laiyipao CI | `.github/workflows/laiyipao-ci.yml`、`.github/workflows/laiyipao-e2e-live.yml` |
| augmentor 入口/样式/构建 | `augmentor/web/src/main.tsx`、`augmentor/web/src/App.tsx`、`augmentor/web/src/index.css`、`augmentor/web/index.html`、`augmentor/web/vite.config.ts`、`augmentor/web/vitest.config.ts`、`augmentor/web/eslint.config.js`、`augmentor/web/package.json`、`augmentor/web/scripts/check-dist.mjs` |
| augmentor 图表 | `augmentor/web/src/lib/echarts.ts`、`augmentor/web/src/components/QualityChart.tsx`、`augmentor/web/src/pages/Analysis.tsx` |
| augmentor CI | `.github/workflows/ai-platform-ci.yml`、`.github/workflows/warnings-gate.yml`、`scripts/check-warnings.mjs` |
| 文档约定/调研 | `docs/STRUCTURE.md`、`docs/README.md`、`docs/design/2026-pc-theme-references.md`（§7.3、§8） |

## 附录 B：本次扫描口径与复算方式

- 文件/行数统计：递归遍历目录，按扩展名计数；`.vue` 行数含 `<template>/<script>/<style>` 全部行。
- CSS 变量使用计数：提取每个 `.vue` 的 `<style>` 段（或 `.css` 文件全文）中 `var(--name` 的出现次数（同文件多次出现累加）；`o2-design.css` 的变量定义用 `(--name)\s*:` 匹配。
- 悬空变量检查：收集 desktop `.vue` 的 `<style>` 中出现的全部 `var(--*)` 名称，与 desktop `.css` 中定义的变量名求差集，结果为空；`--shell-brand`/`--shell-hairline`/`--shell-soft` 由 `AppShell.vue` 自身定义。laiyipao 侧用同样方法发现 `--lyp-text-1` 未定义（仅 `DashboardView.vue`）。
- 硬编码/内联统计：`style={{` 与 `className=` 用字面量匹配非测试 `.tsx/.ts`；硬编码色/px 的上限来自 `designTokens.ratchet.contract.test.ts` 源码中的白名单表，未在本文逐一复算全部数值。
- 依赖"实际使用面"：扫描非测试源码的 `import`/`require` 语句；`package.json` 中的声明与实际 import 的差异已在 §2.1 注明。
- 所有脚本仅读取仓库内文件，输出到 `tmp/`（gitignored）；未执行任何安装、构建、测试或网络访问。
