# AppShell 响应式布局几何的 Playwright spec（t768）

- 尝试：attempt 2，`attempt_id = ea47b3b1-6d67-42d9-9e65-393cdb8d230e`
- 背景：t760 审计结论是 CSS 几何类断言在 jsdom 里无法成立，应挂 e2e 轨；t763 把 R469 的 JS 一半行为化后，保留的源码断言 ③④⑤（移动端 sidebar 隐藏/抽屉、topbar/content 不左移、桌面折叠）正是几何类。

## 取证：现有 Playwright 轨

- 配置在 `oa4rust/` 根，不在 `frontend/apps/desktop`：
  - `playwright.config.ts`：live e2e，`testDir: ./e2e`，需要真实后端与登录（`e2e/LIVE_E2E_ENVIRONMENT.md`）。
  - `playwright.mocked.config.ts`：`testDir: ./e2e-mocked`，纯前端 + `page.route`，不需要后端；webServer 起 `@oa4rust/desktop` 的 vite（127.0.0.1:5173，子路径 `/oa4rust/`）。
- 既有 spec 写法：`e2e-mocked/*.spec.ts` + `support/session.ts`（`loginAsAdmin` 在 context 级 mock `/oa4rust-api/**` 并走 UI 登录）。
- 所以新 spec 放在 `oa4rust/e2e-mocked/shell-reflow.spec.ts`（而非任务示例里的 `apps/desktop/e2e/`），走 mocked 轨：本 spec 只需要 AppShell 的布局，不需要真实后端。

## spec 内容

`shell-reflow.spec.ts`，两个用例，全部用 `getBoundingClientRect()` / `getComputedStyle()`，不读源码字符串：

1. **320px**：登录后断言 `.app-shell` 含 `mobile`、不含 `drawer-open`，`.sidebar` 的 `right <= 0`（被 `translateX(-100%)` 整块移出视口）；`.main-area` / `.topbar` / `.content` 的 `margin-left` 均为 `0px`。点顶栏折叠按钮后 `drawer-open`、sidebar `left >= 0` 且宽度 > 200；再点一次回到隐藏。
2. **1280px**：不含 `mobile`，sidebar 宽度 > 200、`.main-area` margin-left > 200；点折叠后含 `collapsed`，sidebar 宽度与 margin-left 都变小（过渡用 `expect.poll` 等稳定）；再点恢复原值。

说明：模板里 `aria-label="切换侧边栏"` 的 `.logo` 在抽屉内部，抽屉关闭时它在屏幕外、用户点不到；用户实际可达的开关是顶栏 `.collapse-btn`（`aria-label="展开或收起侧边栏"`），spec 点的是后者。

## 注入反证

- 注入：`AppShell.vue:545` 的 `.sidebar { transform: translateX(-100%); ... }` 改为 `transform: none;`。
- 结果：320px 用例在 `expect(await sidebarRight(page)).toBeLessThanOrEqual(0)` 精确变红（`Expected: <= 0`），1280px 用例仍绿。
- 还原后 SHA256 前后一致：`AAF9910A231E70671D0DFB0FD60B66CCF3387688431EB01754EAD1CCEE6B66C6`；`git status` 对该文件无输出。

## 门禁

- `npx playwright test --config=playwright.mocked.config.ts shell-reflow` → 2 passed（还原后复跑）。
- typecheck：`frontend/apps/desktop` 的 `npx tsc --noEmit` → exit 0。`e2e-mocked` 没有自己的 tsconfig（既有 e2e spec 同样不在任何 tsconfig 内），由 Playwright 运行时编译，实跑通过即证明可编译。
- vitest 不受影响：根 `vitest.config.ts` 的 `include: ['**/*.test.ts']`，`.spec.ts` 不在收集范围内；另跑 `packages/ui` 的 AppShell 相关用例全绿。
- docs-integrity：exit 0。
- 未 `git add`/commit/push；未碰 `.local.keys`。

## 本地/CI 运行命令

```
cd oa4rust
pnpm exec playwright test --config=playwright.mocked.config.ts shell-reflow
```

无浏览器时先 `pnpm exec playwright install chromium`。
