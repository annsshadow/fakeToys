# oa4rust 桌面端视觉一致性：前提核实（t451）

- 历史前提核实（2026-12-23 补记）：§2 所指两页手写 `mc-error-banner`/`mc-state` 已由 t454 统一迁至共享 `AsyncState`，三文件行数也已变化；本文仅保留当时前提核实记录，现行状态以 HEAD 为准。
- 日期：2026-12-19
- 范围：`oa4rust/frontend/apps/desktop`
- 结论：**任务书的三条前提与代码现状不符**，本轮没有可验证的改动可做；建议重新定范围（见 §4）。

## 1. 前提核实

| 任务书说法 | 代码事实 | 证据 |
|---|---|---|
| 「aza 4 / arco-vue」「antd vue 初始化位置」「ConfigProvider theme token」 | 桌面端用的是 **naive-ui** + 自研 `o2-design.css` + Tailwind v4，**没有 antd/arco/ConfigProvider** | `frontend/apps/desktop/package.json` 依赖：`naive-ui ^2.45.3`、`tailwindcss 4.3.5`、`@oa4rust/ui`；`src/main.ts:27` 只引入 `./styles/o2-design.css`；主题入口是 `@oa4rust/sdk/vue` 的 `createThemeProvider`（`main.ts:5`） |
| 「抽全局设计 token … 替换 5 个高频页的魔法值」 | **token 已经集中**：`@theme` 定义字体/色板/间距/圆角/阴影/缓动，`:root` 再给语义别名 | `src/styles/o2-design.css:9-24`（`--color-*`、`--spacing-page`、`--radius-card`、`--shadow-elev-1..3`、`--ease-out`）、`:27-40`（`--canvas/--surface/--ink/--brand/...`） |
| 三页需要统一卡片/表格/空态/加载/错误态 | 三页里**没有任何十六进制魔法值**（扫描 `#[0-9a-fA-F]{3,8}`：WorkbenchToday 0、MessageCenterView 0、AccountManagementView 0） | 三文件行数 147 / 100 / 318 |

## 2. 找到的真实不一致（可做，但本轮未做）

- `AccountManagementView.vue:71-72` 用共享组件：`<AsyncState :loading :error @retry>` + `<EmptyState title description>`。
- `WorkbenchToday.vue:14` 与 `MessageCenterView.vue:9-10,23-24` 手写 `mc-error-banner` / `mc-state`，各自重复一套 CSS（`WorkbenchToday.vue:138` 起）。

建议的后续任务：把这两页的手写状态块迁到 `AsyncState`/`EmptyState`（行为不变），用既有契约测试（R27/R527/R91/R613 等）作门禁。

## 3. 本轮未改代码

- 没有做主观的「视觉收口」：这需要人看截图对比，门禁（typecheck/build/test）证明不了视觉一致性；而可机械验证的两件事（token 集中、魔法值替换）现状已经满足。
- 没有引入任何依赖，没有改数据流。

## 4. 限制

- 本轮只做静态阅读，没有启动 dev server 看渲染。
- 若 captain 仍要「三页收口」，请以 §2 的统一状态组件为范围，或提供设计稿/截图标准。
