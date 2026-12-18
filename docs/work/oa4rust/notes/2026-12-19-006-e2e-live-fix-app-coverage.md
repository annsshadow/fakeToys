# e2e-live 失败 1 判定：app-coverage 的 NConfigProvider 断言已过时（t354）

- 日期：2026-12-18
- 背景：e2e-live 首次实跑（run 50258064958，head `e94644797`）44 passed / 2 failed / 17 skipped。
  失败 1：`e2e/app-coverage.spec.ts:192:3 › main.ts source coverage › Uses Naive UI provider`
  `expect(received).toContain(expected) → Expected substring: "NConfigProvider"`。

## 判定：测试过时（不是产品回退）

证据链：

1. `oa4rust/frontend/apps/desktop/src/main.ts` 现在只从 sdk 取主题：
   `import { api, createThemeProvider, setWebSocketBase, useSession } from '@oa4rust/sdk'`，
   且 `import '@oa4rust/ui'` 挂载设计系统；全文件无 `naive-ui` 直接引用、无 `NConfigProvider`。
2. 这是**有意移除**：`git show 283bc16d4 -- oa4rust/frontend/apps/desktop/src/main.ts`
   显示同一提交删掉了 `import { NConfigProvider } from 'naive-ui'`，并把
   `createApp({ render: () => h(NConfigProvider, null, { default: () => h(RouterView) }) })`
   改成 `createApp({ render: () => h(RouterView) })`（提交主题「design system tokens」）。
3. `oa4rust/frontend/packages/sdk/src/theme.ts:55-106` 的 `createThemeProvider()` 只管理
   dark/light 状态、`localStorage`、`matchMedia` 系统跟随，并通过 `applyTheme()` 写
   `<html data-theme>` 与 `meta[name=theme-color]`；它**不**包 `NConfigProvider`。
   主题仍被挂载（CSS 令牌 + data-theme），所以不是功能回退。
4. 全前端已无 `NConfigProvider` 使用点（除该 spec）；`naive-ui` 仍是依赖，组件经
   `@oa4rust/ui` 使用，但不再需要 config provider 包装。

## 改动

`oa4rust/e2e/app-coverage.spec.ts`：把 `Uses Naive UI provider` 改为
`Mounts design system instead of a direct Naive UI provider (t354)`，断言：

- `import '@oa4rust/ui'` 存在（设计系统仍挂载）；
- `createThemeProvider` 与 `themeProvider.init()` 存在（主题仍初始化）；
- `NConfigProvider` 与 `from 'naive-ui'` **不存在**（直接依赖已被有意移除）。

没有删断言、没有改成恒真：重新引入 naive-ui 直依赖或去掉设计系统导入都会红。

## 验证

- 本地真跑（用临时 Playwright 配置跳过 globalSetup，只跑源码覆盖类用例）：
  `pnpm exec playwright test --config <TEMP>/pw.t354.config.ts -g "Mounts design system"`
  → `ok 1 e2e\app-coverage.spec.ts:196:3 › main.ts source coverage › Mounts design system instead of a direct Naive UI provider (t354)`
  → `1 passed (459ms)`。
- grep 级自证（对 main.ts 逐条断言）：5/5 PASS。
- **未在 GitHub Actions 复跑**（本机无法触发 e2e-live；失败 2 属另一任务）。
