# 五端子应用内部布局、去重导航与登录/错误页统一契约

> 版本：v1.0 · 日期：2026-12-30 · 作者：layout-architect（AgentTeams / subapp-layout-unify / t1）
> 上游权威契约：[五端统一 GLASS 主题与统一 PC 主壳架构契约](./unified-pc-shell-contract.md)（下称「壳契约」）、[五端统一构件皮肤规范](./unified-component-skin-spec.md)（下称「皮肤规范」）、[v4 纯 GLASS 验收稿](./preview/README.md)
> 证据基线：[全量特效集成截图目录](./full-fx-shots/)、[全量特效集成报告](./full-fx-integration-report.md)、五端源码几何实测（本文 §1 逐条列出）
> 下游消费者：t2 `oa4rust desktop + H5`、t3 `laiyipao admin + H5`、t4 `augmentor`、t5 `主壳嵌入态布局与工具条收敛`、t6 `五端视觉回归与集成验收`
> 规范用语：**必须**（MUST，验收硬门槛）／**应当**（SHOULD，偏离需在 PR 说明理由）／**可以**（MAY，可选增强）

---

## 0. 本契约要解决什么问题

测试服已上线 `/pct-shell/` + `/oa4rust/`、`/oa4rust-h5/`、`/laiyipao-admin/`、`/laiyipao-h5/`、`/augmentor/`（HTTPS 全 200），用户验收反馈：**「外壳统一了，子应用进去还是乱乱的」**。

从 [05-oa4rust-dark.png](./full-fx-shots/05-oa4rust-dark.png)、[07-laiyipao-admin-dark.png](./full-fx-shots/07-laiyipao-admin-dark.png)、[09-augmentor-dark.png](./full-fx-shots/09-augmentor-dark.png)、[oa4rust-h5-dark.png](./full-fx-shots/oa4rust-h5-dark.png)、[laiyipao-h5-dark.png](./full-fx-shots/laiyipao-h5-dark.png) 与源码实测，内部「乱」集中在五个方面：

1. **重复外壳**：主壳已有顶栏/导航/命令面板/Dock，PC 三子端仍各自渲染 216–248px 侧栏 + 52–64px 顶栏 + 640px 命令面板 + 主题/用户/通知控件，形成「双层壳」。
2. **几何不齐**：顶栏 56 / 52 / 64px，侧栏 248 / 216 / 200(折叠 80)px，内容内边距 20 / 20+24 / 24+24px，命令面板 640 / 680px，z-index 100/200 vs 200/300/900/1000。
3. **密度不齐**：字号基准 13 / 14px、控件 28–44px、行高 36–48px、卡片圆角 8–14px、表单间距 12–20px，三端组件视觉密度互不相同。
4. **登录页各自为政**：OA 桌面 420px 双栏 1100px 宽 + 48px/40px 内边距 + 装饰右栏；来一炮后台 368px 单栏 + 28px/26px + 14px 圆角；两端 H5 一个顶部品牌+全宽卡（桌面视口下被拉伸到 ~1400px），一个居中 hero+128rpx 头像。
5. **错误页缺骨架**：仅 `augmentor/web/src/components/RouteErrorBoundary.tsx` 与 `NotFound.tsx` 有完整 404/边界页；OA 仅列表级 `ListLoadError`，来一炮仅 `LoadErrorAlert` / `LoadErrorCard`，路由兜底直接 `redirect`，无统一标题/说明/重试/返回结构。

**本契约目标**：保留壳契约 §2 的令牌分层、§3.3 的 `pct-shell` v1 协议、§5.2 的全部硬守卫；在「不改既有业务变量、不引入 L0–L3 或降级 UI、不动体积预算」前提下，把五端**内部布局骨架、控件密度、去重导航、登录页与错误页**收拢为同一套可量测的 GLASS 表达。

**品牌语义不变**：OA 靛蓝 / 游戏橙 / AI 蓝继续由 `data-pct-scene="oa|game|ai"` 的场景槽位与既有 `--lyp-*`／`--el-*`／`--canvas`／`--ai-*`／AntD `ConfigProvider` 真源提供；统一的是**几何、密度、层次与交互态**，不是抹平品牌色。

---

## 1. 五端现状差距证据表（代码实测）

| 端 | 布局骨架文件 | 现状几何（与行号） | 差异结论 |
|---|---|---|---|
| `oa-desktop` | `oa4rust/frontend/packages/ui/src/components/AppShell.vue` | `.sidebar` 固定 `width:248px`（:513–514）；`--sidebar-collapsed:64px`（:13）；`.sidebar-header` `var(--topbar-height)`（:520）；`.topbar` `var(--topbar-height)`=56px（:538）；`.content` `padding: var(--space-5)`=20px（:592）；`.workspace-tabs` `min-height:36px`（:568）；`.command-palette` `--ai-cmd-width`=640px（:576）；`z-sticky:200`/`z-dropdown:300`；≤768px `.sidebar` `280px !important`（:602）、`.content` 12px（:606） | 侧栏宽 248 与共享 240 差 8px；顶栏 56 与 `--pct-topbar-h` 60 差 4px；内容 20 与壳 `.pct-shell-main` 24 差 4px |
| `oa-desktop` 登录 | `oa4rust/frontend/packages/ui/src/components/LoginScreen.vue` | `.login-container` `padding:40px; max-width:1100px`（:380–381）；`.login-card` `width:420px; padding:48px 40px`（:385–386）；`.logo-mark` 48px（:396）；`.logo-title` 26px（:408）；`.login-form` `gap:20px`（:426）；`.form-input` `padding:12px 16px`（:442–446）；`.login-btn` `padding:14px`（:539–543）；`.login-decoration` 右栏 max-width:500px（:649–651），≤768px 隐藏（:698） | 双栏 + 大内边距；嵌入态下右侧装饰栏浪费 iframe 宽度，且与来一炮单栏登录完全不同 |
| `oa-h5` | `oa4rust/mobile/src/pages/login/login.vue`、`oa4rust/mobile/App.vue`、`pages.json` | `.login` `padding:88rpx 40rpx 64rpx`（:114–116）；`.brand` 48rpx（:135–136）；`.form` `padding:40rpx 32rpx`（:148–152）；输入 `padding:20rpx 24rpx`（:167–171）；`.submit` `min-height:88rpx`=44px（:209–212）；`pages.json` 5 项 tabBar，原生白色导航条 | 无 `max-width` 约束，桌面视口下登录卡被拉满到 ~1400px（见 `oa4rust-h5-dark.png`）；与来一炮 H5 卡宽/品牌布局不一致 |
| `lyp-admin` | `laiyipao/admin/src/layouts/AdminLayout.vue` | `<el-aside width="216px">`（:377）；`.topbar` `height:52px`（:650–657）；`.main` `padding:20px 24px 40px`（:681）；≤900px 侧栏 `64px !important`（:699）、内容 `14px 12px 32px`（:722）；≤520px 侧栏 `52px !important`（:736）；`.command-trigger` `height:30px`（:748）；`.cmd-panel` `width:min(640px,…)`（:787） | 侧栏 216 / 顶栏 52 / 命令面板 640 与共享 240 / 60 / 680 全部错位；≤900px 使用 `!important` 覆写 |
| `lyp-admin` 登录 | `laiyipao/admin/src/views/LoginView.vue` | `.login-card` `width:min(368px,100%); border-radius:14px; padding:28px 26px`（:143–148）；`.brand-mark` 38px（:157–159）；`.brand-name` 16px（:169–171）；`.hint` 11px（:177–179） | 与 OA 单卡宽度差 52px、圆角差 2px、内边距差 20/14px、字号层级差 1 阶 |
| `lyp-h5` | `laiyipao/miniapp/src/pages/login/login.vue`、`src/styles/tokens.css`、`pages.json` | `.login-hero` `padding:48rpx 0 36rpx`、头像 `128rpx`（:241–257）；`.inp` `height:80rpx; padding:0 20rpx; border-radius:12rpx; font-size:26rpx`（:275–283）；`--fs-xs:22rpx`、`--radius-sm:10rpx`、`--sp-3:12rpx`；无 tabBar | 128rpx 头像 hero + 控件 80rpx 与 OA H5 96rpx 品牌区 + 88rpx 输入/按钮不同；H5 桌面视口同样缺少 480px 内容上限 |
| `aug-web` | `augmentor/web/src/App.tsx`、`src/index.css` | AntD `<Sider collapsible>` 默认 200px/折叠 80px（:102–111）；`<Header className="pct-aug-header">` 默认 64px（:113–115）；`index.css` `.pct-aug-header` `line-height:64px`（:20）；`Content` margin/padding 24px（:28–32）；左侧自带折叠按钮 | 与主壳顶栏形成双层 64px 顶栏；侧栏 200 与 240 差 40px；内容区 24+24 与 OA 20 不一致 |
| 主壳容器 | `packages/pc-shell/shell.css` | `.pct-topbar` 在 `pct.css` 中 `height:64px`；`.pct-frame-toolbar` 44px（:43）；`.pct-shell-active` `padding:16px 20px 108px`（:41）；`.pct-frame-shell` `height:calc(100vh - 64px - 132px)`（:42）；`.pct-command` 680px | `pct.css` 的 64px 顶栏与 `--pct-topbar-h:60px`、壳 `.pct-frame-shell` 的 64px 偏移均需统一为 `var(--pct-topbar-h)`（由 t5 与共享包同步修正） |

---

## 2. 统一布局骨架（PC 三端）

### 2.1 双态规则：`data-pct-embedded`

**属性定义（本次新增，唯一嵌入态开关）**

- 三 PC 薄适配器在 `<html>` 上设置 `data-pct-embedded="true"`（独立运行态为 `"false"` 或不设置），判定条件：`window.parent !== window && window.parent.location.origin === window.location.origin`（在 `oa4rust/frontend/apps/desktop/src/adapters/pctShell.ts:29`、`laiyipao/admin/src/theme/pctTheme.ts:104`、`augmentor/web/src/theme/PctThemeProvider.tsx:49` 既有 `embedded` 判定处接入，**必须**在首帧渲染前同步写入，避免闪烁）。
- 同源 iframe 握手 `pct:theme-sync` 到达后维持 `"true"`；独立访问 `/oa4rust/`、`/laiyipao-admin/`、`/augmentor/` 时为 `"false"`，子应用**必须**完整可用（壳契约 §3.2 禁止事项）。
- 嵌入态样式作用域固定为 `:root[data-pct-embedded="true"]`，规则**必须**落在 `packages/shared-pc-theme/src/components/pct.css`（重新构建生成 `components/pct.css`）或各端薄适配器中；禁止裸元素、`*`、`!important`、`.o2-*`/`.el-*`/`.ant-*` 直接覆盖（壳契约 §2.2 规则 4）。如既有规则带 `!important`（如 `AdminLayout.vue:699` `.sidebar width:64px !important`），嵌入态通过 `display:none` 与 `inert` 关闭整块 chrome，不新增 `!important`。

### 2.2 几何与密度令牌基线（唯一事实来源：`packages/shared-pc-theme/tokens/tokens.json`）

> 不新增业务变量，不改既有品牌变量；以下值直接消费 149 个已验收 `--pct-*` 键。布局类键若需新增（如 `--pct-h5-max-w`），必须按壳契约 §5.4 同步更新令牌基线、生成物与守卫，不得在业务侧私自写字面量。

| 维度 | 令牌 | 统一值 | PC 嵌入态 | PC 独立态 |
|---|---|---|---|---|
| 顶栏高度 | `--pct-topbar-h` | `60px` | 子应用顶栏隐藏；主壳顶栏 60px | 子应用顶栏 60px |
| 侧栏宽度 | `--pct-sidebar-w` / `--pct-sidebar-collapsed-w` | `240px` / `64px` | 子应用侧栏隐藏；主壳统一导航 | 子应用侧栏 240 / 折叠 64 |
| 移动底栏 | `--pct-bottombar-h` | `56px` | 仅子应用内部移动断点生效 | 同左 |
| 内容最大宽 | `--pct-content-max` | `1600px` | 每页 `.pct-page` `max-width:1600px; margin:0 auto` | 同左 |
| 内容内边距 | `--pct-space-4` / `--pct-space-6` | `16px` / `24px` | `16px 20px 20px`（与 `.pct-shell-active` 16/20 对齐，不叠双层留白） | `24px 24px 40px`（与 `.pct-shell-main` 24 对齐） |
| 区块间距 | `--pct-space-4` / `--pct-space-6` | `16px` / `24px` | 卡片网格 gap `16px`；大区块 margin `24px` | 同左 |
| 卡片/面板内边距 | `--pct-space-4` | `16px` | `16px`（表格/表单/列表容器实底） | 同左 |
| 控件高度 | `--pct-control-sm/md/lg` | `28 / 32 / 40px` | 表格筛选/分页 32；表单输入/主按钮 40；标签/紧凑分页 28 | 同左 |
| 行高 | `--pct-row-compact/default/relaxed` | `36 / 40 / 48px` | 表格默认行 40；密集列表 36；可展开行 48 | 同左 |
| 字体层级 | `--pct-fs-xs/sm/base/md/lg/xl/2xl` | `12 / 13 / 14 / 16 / 20 / 24 / 32px` | 辅助 12、正文 13–14、页标题 20–24、统计数字 24–32 | 同左 |
| 圆角 | `--pct-radius-sm/md/lg/xl` | `8 / 12 / 16 / 20px` | 控件 8、表格/输入容器 12、卡片/登录卡/弹窗 16、大容器 20 | 同左 |
| 命令面板/抽屉 | `--pct-command-w` / `--pct-drawer-w` | `680px` / `440px` | 嵌入态 `Ctrl/⌘+K` 转发主壳；独立态 680px | 680px |
| 层级 | `--pct-z-sticky/dropdown/overlay/modal/command/toast/skip` | `200/300/900/1000/1050/1100/1200` | 子应用浮层不得超过主壳 dock 层级干扰；统一取上述令牌 | 同左 |
| 焦点环 | `--pct-focus-width` / `--pct-focus-offset` | `2px` / `2px` | 保留；`--pct-hit-min: 24px` 仅作公共下限，PC 交互目标实际 ≥32px | 同左 |

**必须修正的现存硬编码**

- `packages/shared-pc-theme/src/components/pct.css` 中 `.pct-topbar{height:64px}` → `height:var(--pct-topbar-h)`；同步修正 `packages/pc-shell/shell.css:42` `.pct-frame-shell` 的 `64px` 偏移为 `var(--pct-topbar-h)` 计算，t5 复核 `.pct-shell-main` `min-height:calc(100vh - 64px)`（:12）。
- `oa4rust/frontend/packages/ui/src/components/AppShell.vue:514` 侧栏 `248px` → `var(--pct-sidebar-w)`；`--topbar-height` 在独立态对齐 `var(--pct-topbar-h)`；`--ai-cmd-width` 对齐 `var(--pct-command-w)`（仅改几何引用，**不改** `o2-design.css` 既有令牌值，按壳契约 §5.3 放宽 ratchet 扫描口径）。
- `laiyipao/admin/src/layouts/AdminLayout.vue:377` `width="216px"` → `'var(--pct-sidebar-w)'`；`.topbar height:52px` → `var(--pct-topbar-h)`；`.cmd-panel width:min(640px,…)` → `var(--pct-command-w)`；保留 `--lyp-*`／`--el-*` 真源与 `hardcodedColors.contract.test.ts` 不写色字面量约束。
- `augmentor/web/src/App.tsx` AntD `<Sider width={240} collapsedWidth={64}>`、`<Header>` 通过 `.pct-aug-header` 高度 `var(--pct-topbar-h)`；`index.css` `.pct-aug-content` 内边距对齐 §2.2。

### 2.3 控件密度与材质统一（复用皮肤规范，不写业务真源）

公共层 `.pct-ui` 已覆盖 `.el-*` / `.ant-*` / `.o2-*` 的色板与圆角（见 `packages/shared-pc-theme/src/ui.css`），本阶段补齐**密度与实底**：

| 构件 | 统一规则（`.pct-ui` 作用域或 `.pct-*` 公共类） | 硬约束 |
|---|---|---|
| 卡片/面板 | `padding:var(--pct-space-4); border-radius:var(--pct-radius-lg); border:1px solid var(--pct-border-hairline); background:var(--pct-surface-solid)` | **实底，禁玻璃**；覆盖 `ui.css` 中 `.pct-ui .el-card` 等 `background-image` 的透字风险（壳契约 §2.3 实底安全区） |
| 表格 | 表头 `var(--pct-bg-elevated)`、行高 `var(--pct-row-default)`、单元格 `padding:0 12px`、`font-size:var(--pct-fs-sm)`、行分隔 `var(--pct-border-hairline)`、hover `var(--pct-surface-hover)` | 实底 `var(--pct-surface-solid)`；三端 AntD/Element/o2 表格行高差 ≤2px |
| 表单 | `.pct-field` `gap:6px`；label `var(--pct-fs-xs)` 600；输入 `min-height:var(--pct-control-lg)` 40px、`padding:0 12px`；控件间距 `var(--pct-space-4)` 16px；聚焦环 `0 0 0 2px var(--pct-accent-soft)` | 实底；登录/主表单 40px，表格内联筛选 32px |
| 按钮 | 主按钮 `min-height:var(--pct-control-lg)`、`padding:0 16px`、`border-radius:var(--pct-radius-sm)`；图标按钮 40×40；按钮组 gap `var(--pct-space-2)` 8px | 品牌色由场景槽位/既有真源决定，不改色值；禁用态保留 |
| 标签/徽标/分页 | `font-size:var(--pct-fs-xs)`；分页项 `min-width/height:var(--pct-control-md)` 32px | 圆角 `var(--pct-radius-full)` |
| 页头/区块头 | `.pct-page-head` `padding:var(--pct-space-4) 0`；`.pct-section-head` `margin-bottom:var(--pct-space-3)`；工具条 gap `var(--pct-space-2)` | 标题 `var(--pct-fs-lg)` 20px，副标 `var(--pct-fs-xs)` 12px |
| 弹窗/抽屉/命令面板 | 弹窗 `padding:var(--pct-space-6)` 24px；命令面板 `width:var(--pct-command-w)` 680px、条目 44px；抽屉 `width:var(--pct-drawer-w)` 440px | 强玻璃叠 `--pct-scrim`；`role="dialog"`、键盘与焦点归还原样保留 |

---

## 3. 去重导航规则（嵌入态隐藏 / 独立态统一）

### 3.1 总原则

- **主壳负责全局 chrome**：顶栏、一级场景导航、命令面板（`Ctrl/⌘+K`）、暗/亮、暂停、Dock。
- **子应用负责业务内容**：页面内 tabs、二级导航、面包屑、筛选工具栏、业务页签、表格与表单。
- 嵌入态隐藏的 chrome **必须**同时设置 `display:none` 与 `inert`（或在组件层 `v-if`／条件渲染，但保持路由与状态语义不丢），确保 Tab 键与屏幕阅读器不会进入屏幕外控件；**skip link 与 `<main>` 焦点目标必须保留**（壳契约 §5.2 a11y 硬守卫）。
- 嵌入态 `Ctrl/⌘+K` **必须**发 `pct:command { action: 'open-command' }` 给主壳（壳契约 §3.4），子应用既有命令面板（含 `data-oa-command-search`、`AdminLayout.commandPalette*` 测试契约）**不删除**，仅在嵌入态不弹出自身面板。

### 3.2 逐端隐藏清单（`:root[data-pct-embedded="true"]`）

| 端 | 必须隐藏的重复 chrome（精确选择器/组件） | 必须保留并统一密度的业务导航 | 独立态要求 |
|---|---|---|---|
| `oa-desktop` | **恢复（t2）**：嵌入态保留 `.sidebar`（含 `.sidebar-header`/`.sidebar-nav`/`.sidebar-footer`，宽 `var(--pct-sidebar-w)` 240、折叠 64 与主壳协调）、`.topbar`（含 `.collapse-btn`/`.breadcrumb`/`.search-box`/`.topbar-right`/`.user-dropdown`，高 `var(--pct-topbar-h)` 60）、`.workspace-tabs`、`.tab-bar`，移除 `:inert` 与 `:root[data-pct-embedded="true"]` 下 `.sidebar`/`.topbar`/`.workspace-tabs`/`.tab-bar` 的 `display:none`；仅去重命令面板——嵌入态 `.command-palette`/`.command-palette-backdrop`/`.command-scrim` 保持 `display:none`（`Ctrl+K` 由主壳统一处理，`openCommandPalette` 嵌入态直接 `return`）；双层壳重复由主壳 Dock 删除与 frame toolbar 收敛解决（t5）。 | `.content` 内 `<router-view>` 的所有页面内页签、面包屑、工具栏；嵌入态 `.content` `margin-left:0`、`padding:var(--pct-space-4) 20px var(--pct-space-5)`、`background:transparent` | 顶栏 60 / 侧栏 240+64 / 命令面板 680 / 内容 24；`t2.unifiedLayout.contract.test.ts`、命令面板 `role="dialog"` 与键盘逻辑、e2e `shell-reflow` 全绿 |
| `lyp-admin` | `laiyipao/admin/src/layouts/AdminLayout.vue` 的 `<el-aside class="sidebar">`、`<el-header class="topbar">`、`.command-palette`、`.command-scrim`、`.cmd-*` 弹层 | `.main` 内 `<router-view>` 的页面内 tabs、筛选栏、AI 提示卡；`.main` 改为 `padding:16px 20px 20px`，`background:transparent` | 侧栏 240 / 顶栏 60 / 命令面板 680；`AdminLayout.commandPalette*.test.ts`、`focusVisible`/`skipLink`/`a11y.clickTargets` 全绿 |
| `aug-web` | **恢复**：嵌入态保留 `<Sider>`（`width=240 / collapsedWidth=64`、含底部折叠按钮）与 `<Header className="pct-aug-header">`（含「企业级 AI 训练数据平台」标题），不再 `display:none`；`App.tsx` 用 `inert={!embedded}` 控制可达性——嵌入态可达、独立态 inert。主壳 Dock 已删除，双层壳重复由壳侧收敛（t5）。去重：嵌入态主壳 frame toolbar 已含应用名/路由/同步状态，子应用 Sider/Header 与主壳顶栏视觉连续、不重复一级导航。 | `<Content className="pct-aug-content">` 内页面级导航、工具栏、数据列表；嵌入态内容 `padding:16px 20px 20px`，`max-width:1600px` | Sider 240/64、Header 60、内容 24；`App.test.tsx`、`App.errorBoundary.test.tsx`、R503/R578/R580 等 a11y 契约全绿 |
| `oa-h5` / `lyp-h5` | 嵌入态隐藏 H5 薄适配器注入的「返回主壳」入口（主壳 frame toolbar 已有链接）；其余 uni-app 页面栈与 `pages.json` 原生导航不动 | 页面内容统一 §4.2 宽度与密度 | H5 顶层导航态保留「返回主壳」入口（壳契约 §4.3） |

### 3.3 嵌入态内容区与工具条收敛（t5）

- 主壳 `.pct-frame-toolbar` 44px 保持；`.pct-frame-shell` 高度以 `var(--pct-topbar-h)` 计算，保证 1440×900 下 iframe 视口高度一致，不出现子应用内部二次滚动条套壳。
- 主壳工具条仅保留「应用名 / 路由徽标 / 同步状态 / 重新加载 / 新窗口打开」，**不**增加强度/材质/降级控件；与子应用隐藏后的空白顶栏形成单一连续视觉带。

---

## 4. 五端登录页统一骨架

### 4.1 PC 三端统一规格（单卡居中，实底安全区）

| 元素 | 统一值（令牌） | 说明 |
|---|---|---|
| 页面容器 | `min-height:100%; display:grid; place-items:center; padding:24px; background:var(--pct-bg-base)` | 禁止双栏装饰占据 iframe 宽度；OA `.login-decoration` 在嵌入态及统一骨架下隐藏 |
| 登录卡 | `width:min(420px,100%); padding:32px; border-radius:var(--pct-radius-lg)` 16px；`background:var(--pct-surface-solid); border:1px solid var(--pct-border-hairline); box-shadow:var(--pct-shadow-1)` | **实底**，禁止 `.pct-glass` / `background-image` 玻璃叠加 |
| 品牌行 | `.pct-login-brand` gap `12px`；mark `40×40` `var(--pct-radius-md)`；名称 `var(--pct-fs-lg)` 20px；副标 `var(--pct-fs-xs)` 12px | 品牌色/图标/文案保持各端语义不变 |
| 字段 | `.pct-field` gap `6px`；label `var(--pct-fs-xs)` 12px；输入 `min-height:var(--pct-control-lg)` 40px、`padding:0 12px`；字段间距 `var(--pct-space-4)` 16px | 密码显示、验证码、第三方登录、初始化警告等既有功能与测试 ID 全保留 |
| 主按钮 | `min-height:var(--pct-control-lg)` 40px；`width:100%`；`border-radius:var(--pct-radius-sm)`；gap 8px | 品牌强调色按场景槽位，不改既有按钮色值 |
| 提示/错误 | 错误 `var(--pct-danger)` 文本 12px；辅助提示 `var(--pct-fs-xs)` 12px；`.pct-alert--danger` 用于初始化告警 | 保留 `role="alert"` / `aria-live` |
| 第三方登录 | 按钮 `40×40`，gap `var(--pct-space-2)` 8px | 仅 OA 有，保留；不向其他端新增 |

**逐端落点**

- `oa4rust/frontend/packages/ui/src/components/LoginScreen.vue`：`.login-container` 去 `max-width:1100px` 与 `padding:40px`→`24px`；`.login-card` `padding:48px 40px`→`32px`、`width:420px`→`min(420px,100%)`；`.login-decoration` 在 `:root[data-pct-embedded="true"]` 与统一骨架下 `display:none`；`.logo-mark` 48→40px、`.logo-title` 26→20px；`.login-form gap:20px`→`16px`；`.form-input` 统一 `min-height:40px; padding:0 12px`；`.login-btn padding:14px`→`0 16px; min-height:40px`；`.oauth-btn` 44→40px。
- `laiyipao/admin/src/views/LoginView.vue`：`.login-card` `width:min(368px,100%)`→`min(420px,100%)`，`border-radius:14px`→`var(--pct-radius-lg)`，`padding:28px 26px`→`32px`；`.brand-mark` 38→40px、`.brand-name` 16→`var(--pct-fs-lg)` 20px、`.hint` 11→`var(--pct-fs-xs)` 12px；`el-button` 显式 `min-height:40px`；保留 `admin` 默认账号、`BOOTSTRAP_ADMIN_PASS` 引导与 AI 提示文案（仅几何变化，不改文案与 `--el-*` 品牌橙色）。

### 4.2 H5 两端统一规格（窄屏卡片 + 桌面视口不拉伸）

| 元素 | 统一值 | 说明 |
|---|---|---|
| 视口内容上限 | `max-width:480px; margin:0 auto; width:100%` | **关键修复**：`oa4rust-h5-dark.png` 在 1440px 视口下登录卡被拉满 ~1400px；两端 H5 在桌面视口必须收束为 480px 居中列，手机视口自然铺满 |
| 页面内边距 | `padding:24px 16px 32px`（对应 375px 设计稿 48rpx / 32rpx / 64rpx） | 仅 H5 编译产物；不改 `src/uni.scss` 与小程序端 |
| 品牌区 | mark `48×48`、名称 `var(--pct-fs-lg)` 20px、副标 `var(--pct-fs-xs)` 12px、下间距 `24px` | OA 现有 96rpx mark / 48rpx 名称与来一炮 128rpx 头像 hero 收敛到同一层级；两端品牌图形与文案保留 |
| 登录卡 | `padding:24px 16px; border-radius:var(--pct-radius-lg)` 16px；`background:var(--pct-surface-solid)`；实底 | 与 PC 一致的实底安全区 |
| 输入/主按钮 | `min-height:44px`（触摸目标 ≥44px）、`border-radius:var(--pct-radius-sm)` 8px；字段间距 `16px` | 保留 OA 验证码选项、来一炮密码强度提示与 AI 提示；保留 `3rpx/2rpx` 焦点环与 reduce 兜底 |
| 错误提示 | `var(--pct-fs-xs)` 12px、`role="alert"` | 文案与国际化键不动 |

---

## 5. 五端错误页与空态统一骨架

### 5.1 统一结构（`.pct-error-state`）

```
┌─────────────────────────────────────────┐
│  [状态图标 40px，danger/warning/info]    │
│  标题  var(--pct-fs-md) 16px 600        │
│  说明  var(--pct-fs-sm) 13px secondary  │
│  [详情摘要 var(--pct-fs-xs) 12px，可选]  │
│  [主操作 40px]  [次操作 40px]            │
└─────────────────────────────────────────┘
```

- 容器：`width:min(520px,100%); margin:0 auto; padding:32px; display:flex; flex-direction:column; align-items:center; gap:12px; text-align:center; border-radius:var(--pct-radius-lg); background:var(--pct-surface-solid); border:1px solid var(--pct-border-hairline)`（实底安全区）。
- 标题/说明/操作按钮/焦点环全部使用 `--pct-*` 令牌；主操作 40px（H5 44px）、次操作 40px（H5 44px）；图标语义色用 `--pct-danger-fill` / `--pct-warning-fill` / `--pct-info-fill`。
- 无障碍：错误标题所在容器 `role="alert"` 或 `aria-live="assertive"`；重试按钮有明确 `aria-label`；404 页提供返回入口与可达主内容。

### 5.2 逐端落点

| 端 | 覆盖场景 | 现状文件 → 统一动作 |
|---|---|---|
| `oa-desktop` | 路由兜底（现 `redirect:/login`）、`ListLoadError`、页面级请求失败 | 新增统一 404/错误页组件（复用 `.pct-error-state`），路由 catch-all 渲染真实 404 页而非静默跳登录；`ListLoadError` 收敛到同一骨架与按钮密度；既有登录守卫测试不破 |
| `oa-h5` | 登录失败、加载失败、空数据 | 页面错误态收敛到 §5.1（H5 密度：padding 20px、按钮 44px）；保留 `role="alert"` 与 `login-guard.test.ts` |
| `lyp-admin` | 路由兜底（原 `redirect:/admin/dashboard`）、`LoadErrorAlert` / `LoadErrorCard` | 已彻底解决冲突：catch-all 改为 `name:'not-found'` 的真实 404 页 `NotFoundView.vue`（复用 `.pct-error-state` 520px 骨架、含返回数据看板按钮与 `role="alert"`），同步把 `laiyipao/admin/tests/router.test.ts` 原重定向断言升级为 404 页断言；`LoadErrorAlert`/`LoadErrorCard` 仍按 §5.1 承接数据加载错误态。 |
| `lyp-h5` | 接口失败（见 `laiyipao-h5-dark.png`「无法连接服务器」）、空态 | `LoadErrorCard` 收敛到 §5.1（padding 20px、按钮 44px），保留重试/提示文案与 `shake` 动效的 reduce 兜底 |
| `aug-web` | `NotFound.tsx`、`RouteErrorBoundary.tsx`、`ResultError.tsx` | AntD `Result` 外观收敛到 §5.1 几何与密度（保留 404 文案、路径展示、返回/重试操作与 `RouteErrorBoundary.reload.test.tsx`、`App.routing404.test.tsx`） |

---

## 6. 验收门禁与守卫（t6 执行）

### 6.1 视觉与几何量测（1440×900 dark/light）

对五端登录页、主导航/工作台页、错误页各截 dark/light 图，使用 DOM `getComputedStyle` 断言（容差 ±2px）：

1. PC 嵌入态重复 chrome 收敛：`oa-desktop` 的 `.sidebar`/`.topbar`/`.workspace-tabs`/`.command-palette`、`lyp-admin` 的 `.sidebar`/`.topbar`/`.command-palette` 仍 `display:none` 且 `inert`；**`aug-web` 的 `.ant-layout-sider`/`.pct-aug-header` 恢复显示与可达**（`inert={!embedded}`，嵌入态可达、独立态 inert），主壳 Dock 已删除、frame toolbar 收敛为单一视觉带（t5），去重由壳侧完成而非隐藏子应用侧栏。
2. PC 嵌入态内容区 `padding` = `16px 20px 20px`（±2px）；独立态 = `24px 24px 40px`（±2px）；内容最大宽 ≤1600px。
3. PC 登录卡宽 `420px`（±2px）、`padding:32px`（±2px）、`border-radius:16px`、`background-image:none`、`backdrop-filter:none`；OA 无 `.login-decoration` 可见。
4. H5 登录与内容容器在 1440px 视口下 `width ≤480px` 且水平居中；输入与主按钮高度 ≥44px。
5. 三 PC 端同类型表格行高差 ≤2px、输入高度差 ≤2px、主按钮高度差 ≤2px、卡片 padding 差 ≤2px。
6. 错误页均存在标题、说明、至少一个主操作按钮，`role="alert"`/`aria-live` 存在。
7. 每端 dark/light 均通过对比度复算（正文/次要/三级 ≥4.5:1，控件边界 ≥3:1）。

### 6.2 硬守卫保留（原样不动，引用壳契约 §5.2）

CSP（`laiyipao/admin/tests/csp_meta.test.ts` 等）、对比度与令牌版本（`designTokens.contract.test.ts`、`tokens.contract.test.ts`、`designTokens.ratchet.contract.test.ts`）、a11y（`pages.a11y.test.ts`、`focusVisible.contract.test.ts`、`skipLink.test.ts`、`a11y.clickTargets.test.ts`、命令面板焦点归还、3rpx/2rpx 焦点环、reduce 兜底）、品牌语义只读（`hardcodedColors.contract.test.ts`、`visual_system.contract.test.ts`、`C9.designSystemConvergence.contract.test.ts`、`colorScheme.contract.test.ts`）、运行流畅（INP p75 ≤150ms、CLS ≤0.05、长任务 ≤50ms、canvas ≤1、DPR ≤2、离屏即停、零 webfont/零外链）。

### 6.3 本阶段新增守卫（建议 t6 与壳契约 §5.4 一并落地）

1. **嵌入态去重守卫**：`oa4rust`/`laiyipao` 三 PC 薄适配器均存在 `:root[data-pct-embedded="true"]` 规则。**`oa-desktop` 与 `lyp-admin` 已恢复嵌入态侧栏/顶栏显示与可达**（与 `aug-web` 一致：`inert={!embedded}` 或移除 `inert`/`display:none`），仅保留命令面板去重（`.command-palette`/`.command-palette-backdrop`/`.command-scrim` 嵌入态 `display:none`，`Ctrl+K` 由主壳统一处理）；主壳 Dock 已删除、frame toolbar 收敛为单一视觉带（t5），去重由壳侧完成而非隐藏子应用侧栏；禁止新增面向用户的强度/材质/降级选项 UI（`data-pct-tier`/`data-pct-material`/`data-pct-motion` 选择控件）。
2. **布局令牌一致性守卫**：新规则右值只允许 `var(--pct-*)` 或既有品牌变量读取；公共层禁止裸元素、`*`、`!important`、`rpx`、未加前缀 keyframes、`.o2-*`/`.el-*`/`.ant-*` 直接覆盖；`src/*.css` 与生成物 `npm run build --check` 一致。
3. **登录/错误页骨架守卫**：五端登录卡与错误态均引用 `.pct-login-*`／`.pct-error-state` 或等价 `.pct-*` 公共类；H5 内容宽上限 480px 规则存在。
4. **体积预算不动**：本契约不新增或收紧任何 gzip/KB 上限断言；`check-budget.mjs`、`size-report.mjs`、`check-dist.mjs` 继续仅记录实测（壳契约 §5.5）。

### 6.4 分工边界

| 任务 | 必改范围（按本文） | 不可越界 |
|---|---|---|
| t2 `oa-layout-dev` | §2.2 OA 几何、§3.2 `oa-desktop` 隐藏清单、§4.1 OA 登录、§5.2 OA 错误页；`oa4rust/mobile` §4.2 与 §5.2 | 不改 `o2-design.css` 令牌值、不改 OAuth/CSP/路由 base、不改 mobile 非 H5 端 |
| t3 `lyp-layout-dev` | §2.2 admin 几何、§3.2 `lyp-admin` 隐藏清单、§4.1 admin 登录、§5.2 admin 错误页；`miniapp` §4.2 与 §5.2 | 不改 `--lyp-*`/`--el-*` 真源与 `tokens.css` 版本、不改 CSP meta 与 Element Plus 按需加载、不改小程序/App 端 |
| t4 `aug-layout-dev` | §2.2 AntD Sider/Header/Content 几何、§3.2 `aug-web` 恢复嵌入态 Sider/Header 显示与可达（`inert={!embedded}`）、满档特效承载（`.pct-glow-border`/`.pct-reveal`/`.pct-grad-text`/`.pct-aurora`）、§5.2 `NotFound`/`RouteErrorBoundary`/`ResultError`；同步更新契约 §3.2/§6.1/§6.3 augmentor 段与构件守卫 | 不改 `vite.config.ts` manualChunks、`check-dist.mjs` 结构性不变量与既有 a11y 契约 |
| t5 `shell-layout-dev` | §2.2 `.pct-topbar`/`.pct-frame-shell` 64→`var(--pct-topbar-h)`、§3.3 工具条收敛与嵌入态 iframe 视口高度 | 不直接操作子应用 DOM/store、不加降级 UI 或体积门禁 |
| t6 `layout-verifier` | §6.1 五端 1440×900 dark/light 视觉回归与几何量测、§6.2 硬守卫全绿、§6.3 新增守卫核验 | 不把降级 UI 或档位切换当作通过条件；不以体积增长判失败 |

---

## 7. 验收核对清单（t1 交付）

- [x] 基于 `docs/design/full-fx-shots/` 五端截图与源码行号给出「外壳统一、里面乱」的证据表
- [x] 统一 PC 嵌入态/独立态几何骨架（`data-pct-embedded` 双态 + `--pct-*` 令牌基线 + 现存硬编码逐条修正）
- [x] 统一卡片/表格/表单/按钮/页头/弹窗/命令面板的控件密度与实底安全区
- [x] 定义嵌入态重复顶栏/侧栏/命令面板/主题与用户控件的隐藏 + `inert` 规则，并保留子应用独立运行与全部 a11y 契约
- [x] 统一五端登录页骨架（PC 单卡 420px 实底、H5 ≤480px 不拉伸）
- [x] 统一五端错误页骨架（`.pct-error-state` + 逐端落点；OA 与 `lyp-admin` 的 404 均不再静默 redirect，统一渲染真实 404 页）
- [x] 明确保留 CSP/对比度/a11y/品牌语义/运行流畅硬守卫，不引入 L0–L3 或降级 UI，不动体积预算
- [x] 给出 t2–t5 逐端必改清单与 t6 可量测验收门禁
