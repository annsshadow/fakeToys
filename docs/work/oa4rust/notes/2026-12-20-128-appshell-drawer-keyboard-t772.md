# AppShell 移动端抽屉键盘与焦点可用性（t772）

- 尝试：attempt 2，`attempt_id = 63decdf2-9e97-4d73-a973-a44226c26515`
- 相关：t768 的几何 spec `oa4rust/e2e-mocked/shell-reflow.spec.ts` 观察到关闭抽屉时内部 logo 不可达、顶栏 `.collapse-btn` 才是可达开关。

## 1. 取证：现状清单（改前，`frontend/packages/ui/src/components/AppShell.vue`）

| 能力 | 现状 | 证据 |
| --- | --- | --- |
| 抽屉形态 | `.sidebar`（`<aside>`）在 `@media (max-width:768px)` 下 `transform: translateX(-100%)` 隐藏，`.app-shell.mobile.drawer-open .sidebar` 时 `translateX(0)` | AppShell.vue:544-548 |
| 开合状态 | `mobileDrawerOpen` ref + `toggleSidebar()` 按 `isMobile` 分支 | :240、:335-341 |
| 开关按钮 | 顶栏 `.collapse-btn`，`aria-label="展开或收起侧边栏"`；侧栏头部 `.logo`（role=button、tabindex=0，`aria-label="切换侧边栏"`） | :50、:9 |
| `aria-expanded` / `aria-controls` | **都没有**（两个开关都没有） | :9、:50 |
| Escape 关闭 | **没有**（整个组件唯一的 Esc 处理是命令面板） | 只有 :175 `@keydown.esc.prevent` |
| 打开后焦点进入抽屉 | **没有** | 无相关代码 |
| 关闭后焦点归还开关 | **没有** | 无相关代码 |
| Tab 焦点陷阱 | 抽屉**没有**；`installFocusTrap` 已存在但只用于命令面板 | focusTrap.ts:22、AppShell.vue:362 |
| 抽屉关闭时 | 侧栏内容仍在可访问树、仍可 Tab 进入（无 `inert`/`aria-hidden`） | :7 |
| 遮罩 / 点外关闭 | 没有（本轮记录，不做） | :5-7 |

## 2. 判定缺陷与最小修复

1. 开关没有 `aria-expanded`/`aria-controls` ⇒ 顶栏按钮补 `aria-controls="shell-sidebar"` 与 `:aria-expanded`（移动端=抽屉开合，桌面端=未折叠）。
2. 抽屉打开后键盘无法关闭（Escape 缺失）、焦点不进入抽屉 ⇒ 打开时用既有 `installFocusTrap(sidebar, collapseBtn)`：焦点移到抽屉第一个可聚焦元素、Tab/Shift+Tab 不逃出、关闭时 `release()` 把焦点还给顶栏开关。
3. 抽屉打开后按 Escape 无反应 ⇒ document 级 `keydown` 监听（仅在移动端抽屉打开时）关闭抽屉。
4. 抽屉关闭时内部仍可被 Tab 到 ⇒ 移动端关闭态给 `.sidebar` 加 `inert`。

不做的（记录在案）：遮罩/点外关闭、点击导航项后自动关抽屉、把抽屉改成 `role="dialog"`。

## 3. 测试（先红后绿）

- jsdom 行为测试：`apps/desktop/src/components/AppShell.drawerKeyboard.behavior.test.ts`（真挂载 AppShell；AppShell 的既有 jsdom 测试都在 `packages/ui`，但本单按 captain 要求放 `apps/desktop`，用其 vite alias 指向 ui 源码）。
  - RED（改前）：3 failed。第 1 条 `AssertionError: expected null to be 'false'`（无 aria-expanded）；第 2、3 条也失败（无焦点陷阱、无 inert）。
  - GREEN（改后）：3 passed。
- Playwright：`oa4rust/e2e-mocked/shell-drawer-keyboard.spec.ts`（320px 下 Enter 打开、Shift+Tab 回绕、Escape 关闭并归还焦点、几何可见性）→ 1 passed；几何 spec `shell-reflow` 复跑 2 passed。
- 回归：`packages/ui` 全量 22 文件 / 88 用例 passed。

## 4. 注入反证

把 watcher 里的 `drawerFocusTrap?.release()` 改成 `drawerFocusTrap = null`（关闭抽屉时不释放、不归还焦点）：

- jsdom：`3 tests | 1 failed`，只有第 1 条红：`AssertionError: 关闭后焦点没有回到顶栏开关: expected <div …> to be <button …>`；Tab 与 inert 两条仍绿。
- Playwright：同一条 spec 在下述断言红（`Expected: true / Received: false`，焦点仍在抽屉内）。
- 还原后 SHA256 前后一致：`ACC5F2223354038DC85B325324906C27097602F368C7A3CF648890FD0F93FDCD`。

## 5. 门禁

- 定向 vitest：`npx vitest run src/components/AppShell.drawerKeyboard.behavior.test.ts` → 3 passed。
- Playwright mocked：`shell-drawer-keyboard` 1 passed；`shell-reflow` 2 passed。
- typecheck：`apps/desktop` `npx tsc --noEmit` exit 0；`packages/ui` `npx tsc --noEmit` exit 0。
- docs-integrity：exit 0（58 份 solutions、失效 0、tracked 7478）。
- 未 `git add`/commit/push；未碰 `.local.keys`。
