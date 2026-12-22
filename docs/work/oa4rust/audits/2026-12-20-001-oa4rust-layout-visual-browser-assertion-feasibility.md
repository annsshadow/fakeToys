# 布局/视觉契约的浏览器断言方案可行性（T760，只读调查）

- 日期：2026-12-20
- 性质：**只读调查**，零代码改动（未装依赖、未改 package.json、未做原型）。
- 背景：note 088 收线后，布局/样式/几何三族在 jsdom 里不可观测：
  `AppShell.layoutTokens.contract.test.ts`（11）、`AppShell.offsetGeometry.contract.test.ts`（5）、
  `R469.reflow.contract.test.ts`（3）。

## 1. 现状（文件:行号证据）

### 1.1 测试栈

| 事实 | 证据 |
|---|---|
| 主测试栈是 vitest + jsdom；默认环境 node，逐文件用 `@vitest-environment jsdom` 注解 | `oa4rust/vitest.config.ts:19`（`environment: 'node'`）；`oa4rust/package.json` devDeps（`vitest ^5.1.2`、`jsdom ^31.0.1`） |
| a11y 用 axe-core，跑在 jsdom | `oa4rust/package.json`（`axe-core ^4.14.1`、`test:a11y`）；`.github/workflows/oa4rust-web.yml:83-84` |
| jsdom 看不见 SFC `<style>` 与布局 | 既有 note 085/088 的结论；本调查的三族断言对象就是 `<style>` 文本与媒体查询（见 §1.3） |

### 1.2 浏览器与 CI

| 事实 | 证据 |
|---|---|
| **Playwright 已经装了**（不是从零引入） | `oa4rust/package.json` devDeps：`@playwright/test 1.65.2`；scripts：`test:e2e: playwright test`、`test:e2e:list` |
| 已有 Playwright 配置（e2e 目录、串行、CI 重试、两个 Chromium project、**没有 webServer**） | `oa4rust/playwright.config.ts:9`（`testDir: './e2e'`）、`:13`（CI 重试 2）、`:16`（`workers: 1`）、`:37`（projects）；`BASE_URL` 由外部提供，配置里无 `webServer` |
| 已有 e2e 语料与 live 环境说明 | `oa4rust/e2e/`：**7 个 spec**（`app-coverage`、`designer-roundtrip`、`live-gui-expanded`、`meeting-business`、`oa-flows-live`、`r11-five-flows`、`workflow-runtime`）+ `global-setup.ts`、`support/live.ts`、`LIVE_E2E_ENVIRONMENT.md` |
| 本地浏览器二进制已缓存 | `%LOCALAPPDATA%\ms-playwright` 实测含 `chromium-1248`、`chromium-1255`、`chromium_headless_shell-*` |
| CI 里 **e2e-live 只在手动 dispatch 跑**，且失败不阻塞 PR | `.github/workflows/oa4rust-web.yml:121-130`（:121-126 注释明说「只在手动 dispatch 时跑，失败不阻塞 PR」；:127 `e2e-live:`、:128 `if: github.event_name == 'workflow_dispatch'`、:130 `timeout-minutes: 45`） |
| CI 的常驻前端门禁是 frontend-qa（vitest/a11y/coverage/mobile/typecheck/build） | `.github/workflows/oa4rust-web.yml:45-118` |
| **没有** Playwright 组件测试包 | `oa4rust/package.json` 实测无 `@playwright/experimental-ct-*`（脚本列举所有依赖后按 `experimental-ct|component` 过滤为空） |

### 1.3 三族断言的对象

| 族 | 断言对象 | 证据 |
|---|---|---|
| `AppShell.layoutTokens` | 5 条 CSS 令牌声明（`var(--sidebar-width)`、`--topbar-height`、`--space-*`、`--z-*`、无 `0.6s`）+ 1 条对模板 `<nav/@click>` 的静态扫描 | `AppShell.layoutTokens.contract.test.ts:21-44`、`:46-64` |
| `AppShell.offsetGeometry` | 4 条：无内联 `marginLeft`、`.main-area` 是唯一偏移源且折叠收窄、移动端媒体查询 `margin-left:0`、顶层 `.content` 无第三条 margin | `AppShell.offsetGeometry.contract.test.ts:26-53` |
| `R469.reflow` | 1 条 JS 抽屉状态（`mobileDrawerOpen`、`toggleSidebar` 分支、`drawer-open` 类）+ 3 条 `@media (max-width: 768px)` 内的 transform/margin | `R469.reflow.contract.test.ts:34-70` |

## 2. 三条路线的最小成本

### (a) Playwright 组件测试（vite 预览 + 几何断言）

- 需要新增 `@playwright/experimental-ct-vue`（**未装**）、CT 配置、vite 插件与每组件 fixture。
- 收益：单独挂载 AppShell，不需要后端。
- 成本：**M–L**（新依赖 + 第二套 runner + CI 新步骤）。与 (b) 相比，唯一多出来的是「不用起完整应用」，而我们已有 e2e 应用可复用。

### (b) CI 里跑真实浏览器的 headless 断言（复用现有 e2e 栈）

- 依赖已具备：`@playwright/test` + Chromium（本地已缓存；GitHub runner 需 `npx playwright install chromium`，约 30–60 s）。
- 做法：新增 `e2e/layout-contracts.spec.ts`，在 1280×800 与 320×800 两档用 `getComputedStyle` 断言：
  侧栏宽度解析值、顶栏高度、`.main-area` 的 `margin-left`（展开/折叠）、移动端 `.topbar/.content` 的 `margin-left: 0`、
  `.sidebar` 的 `transform`；R469 的 `drawer-open` 类在点击后出现。
- 不需要后端：三族都是纯前端几何；可用 `vite preview` 起桌面构建，或先挂在现有 e2e-live（已有真后端与种子）。
- 成本：**S–M**（一个 spec + 可选一条 workflow 步骤）。CI 时间：**+1.5–3 min**。
- 稳定性风险：**中**。`getComputedStyle` 的 width/margin/z-index 是确定值（不受字体/DPR/截图差异影响），但需要等路由与渲染稳定；重试上限已有（CI retries 2）。

### (c) 不做浏览器，改纯函数/快照

- 能纯函数化的只有 `R469.reflow` 的 JS 一半（挂载 AppShell、改视口、点 toggle，断言 `drawer-open` 与折叠状态）——**S**，零新依赖，jsdom 就能做。
- CSS 令牌/媒体查询无法纯函数化：把 CSS 解析成 AST 再快照，仍然只是源码断言的另一种写法，**证明不了计算样式**。

## 3. 推荐

**分两步（都不需要新依赖）：**

1. **先做 R469 的 jsdom 行为断言**（S，0.5 天）：真挂载 AppShell，窗口宽度 320 时点侧栏开关，断言 `drawer-open` 类出现/消失、桌面宽度下改的是折叠态。它覆盖三族里唯一能在 jsdom 观测的那一半，并把 R469 的 3 条源码断言降到 2 条 CSS 断言。
2. **CSS 几何/令牌走路线 (b)**（M，1–2 天含稳定化）：写一个 Playwright spec，用 `getComputedStyle` 断言三族的计算值；先挂到现有 `e2e-live`（手动 dispatch），稳定后再考虑进 frontend-qa。

**不推荐 (a)**：为 3 个契约文件引入第二套 runner 与新依赖，收益与 (b) 相同；**不推荐 (c) 单独使用**：它只能覆盖 R469 的 JS 一半，CSS 面仍不可观测。

- CI 时间：+1.5–3 min（浏览器安装 + spec）。
- 稳定性风险：中；通过「确定性计算值断言 + 不用截图 + 已有 retries」控制。

## 4. 边界

- 只读：未改任何产品/测试代码，未装依赖，未改 `package.json`。
- 未碰 `.local.keys`，未 git 操作。
- 门禁：`node scripts/check-docs-integrity.mjs` → EXIT=0（见任务回执）。
