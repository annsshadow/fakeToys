# t551 退出登录确认框：同一次 Enter 的 keyup 直接确认

## 1. 问题

在 H5 上，用键盘在「退出登录」按钮上按 Enter/Space：keydown 同步打开确认框，同一次按键的 keyup 冒泡到弹层的全局确认，弹层立即以 confirm 关闭，`POST /me/logout` 随即发出并跳登录页。实测（t534 验收遗留）：keydown 后 0 请求 → keyup 后 POST。与 t533 放弃本局同源。

- 入口：`laiyipao/miniapp/src/pages/me/me.vue:706` `@keydown.enter="confirmLogout" @keydown.space.prevent="confirmLogout"`。
- 确认框：`laiyipao/miniapp/src/pages/me/me.vue:1354` `confirmLogout()` → `uni.showModal`（:1358），`success: r => resolve(!!r.confirm)`。
- 平台行为：弹层默认把 Enter 映射到确认按钮；keyup 与打开弹层的按键是同一次物理按键。

## 2. 依据

- 同源先例：t533 在 `battle.vue` 的 `abandon()` 用 `swallowNextKeyup`（`battle.vue:2511-2532`、`:2540-2553`）；t393 在 `shop.vue` 同模式。
- 只吞「紧随其后的同一个键」的 keyup：之后再按 Enter 仍能正常确认；弹层关闭时清理监听，避免残留。
- 必须保持模板 handler 与 @click 表达式一致：`R578.meKeyboardA11y.contract.test.ts` 第 9 条与 `R580.nativeButtonKeyboardA11y.contract.test.ts` 都要求 `@keydown` handler 同时是某个 `@click` 的 handler。Vue 对方法引用会自动传入事件对象，因此 `confirmLogout(keyEvent?: Event)` 无需改模板即可拿到 KeyboardEvent。

## 3. 改动

- `laiyipao/miniapp/src/pages/me/me.vue`
  - `confirmLogout(keyEvent?: Event)`：守卫后、showModal 前，若键为 Enter/Space 则 `swallowNextKeyup(key)`；弹层 resolve 后 `swallowKeyupCleanup?.()`。
  - 新增 `normalizeKey` / `swallowNextKeyup` / `swallowKeyupCleanup`（与 battle.vue t533 同实现，capture 阶段 stopPropagation）。
  - `onUnload`（:1809-1815）补 `swallowKeyupCleanup?.()`：确认框未关闭就离开页面时不残留监听。
- `laiyipao/miniapp/src/pages/me/me.test.ts`
  - api mock 补 `logout: vi.fn()`。
  - 新增「t551 键盘退出：打开确认框的那次 Enter 不得在 keyup 时直接登出」：模拟平台把 keyup 映射到确认；断言 keyup 后未登出、确认框仍打开，第二次 keyup 才 `logout` 一次。

## 4. 验证

- RED（临时把 me.vue 还原到 HEAD）：`pnpm vitest run src/pages/me/me.test.ts -t t551` → **1 failed | 32 skipped (33)**，失败断言正是「同一次按键的 keyup 不得直接登出」（logout 被调用 1 次）。
- GREEN（修复后）：`pnpm vitest run src/pages/me/me.test.ts` → **33 passed (33)**。
- 键盘契约：`pnpm vitest run src/pages/me/me.test.ts src/pages/R578.meKeyboardA11y.contract.test.ts src/pages/R580.nativeButtonKeyboardA11y.contract.test.ts` → **3 files / 45 passed**。
- 静态门禁：`pnpm type-check`、`pnpm run lint` 通过；`pnpm run a11y:check` → `[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`。
- 全量：`pnpm test` → **332 files passed | 1 skipped (333)；2919 tests passed | 2 skipped (2921)**。

## 5. 遗留风险

- jsdom 里用 document keyup 监听模拟弹层确认，验证的是「吞键 + 弹层仍开」的逻辑；平台弹层真实焦点顺序仍需真机/浏览器走查。
- 只处理 Enter/Space 两个激活键；其它键不会打开弹层，无需吞。
- 回归发现：首次把模板改成 `confirmLogout($event)` 会破坏 R578/R580 的「handler 复用 @click 表达式」契约，已改回方法引用（Vue 自动传事件）。后续在 me.vue 上加键盘绑定时应保持同一表达式。
