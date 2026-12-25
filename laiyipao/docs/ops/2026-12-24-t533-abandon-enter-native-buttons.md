# t533 放弃本局 Enter 误确认 + 六处原生 button 键盘不可达

## 1. 问题

- 战斗页「放弃本局」按钮已具备 role/tabindex，但 `@keydown.enter="abandon"` 直接调用 `abandon()`：
  `uni.showModal` 打开后，同一次按键的 keyup 会被平台映射为「确认」，键盘用户按下 Enter 打开确认框的同时就真的放弃了。
- `me.vue` / `endgame.vue` / `mail.vue` 的 6 处原生 `<button>` 在 H5 被渲染为自定义元素 `uni-button`，
  没有 role/tabindex/keydown，键盘完全无法聚焦与激活。

## 2. 依据

- `laiyipao/miniapp/node_modules/@dcloudio/uni-h5/dist/uni-h5.es.js:2417`：
  `createVNode("uni-button", mergeProps({ref, onClick, id, class}, booleanAttrs(disabled/loading/plain)))`，不挂 tabindex/role/keydown。
- 先例 `laiyipao/docs/ops/2026-12-23-t432-shop-buy-double-confirm.md`（t432：平台弹层把 Enter 映射到确认）。
- `laiyipao/miniapp/src/subPackages/extra/pages/shop/shop.vue:456-511` 的 `swallowNextKeyup` / `normalizeKey` 模式。
- R-series 契约口径：伪按钮需 role=button / tabindex=0 / aria-label / keydown 复用 @click。

## 3. 改动

- `laiyipao/miniapp/src/pages/battle/battle.vue`：顶部与结算兜底两处放弃绑定改为 `abandon($event)`；
  新增 `swallowKeyupCleanup` / `normalizeKey(k)` / `swallowNextKeyup(key)`（document keyup 捕获，stopPropagation 后清理）；
  `abandon(keyEvent?)` 在 showModal 前吞掉 enter/space 的 keyup，modal resolve 后清理。
- `laiyipao/miniapp/src/pages/me/me.vue:594/653/706`、`laiyipao/miniapp/src/subPackages/extra/pages/endgame/endgame.vue:8/13`：
  补 `role="button" tabindex="0"` 与 aria-label，`@keydown.enter` / `@keydown.space.prevent` 复用原 @click 表达式。
- `laiyipao/miniapp/src/subPackages/extra/pages/mail/mail.vue:18`：补 `:aria-label`（已领取 / 领取中 / 领取奖励）、
  `:aria-disabled`（与 :disabled 同表达式）、role/tabindex，keydown 复用 `claim(m.id)`（claim 内部已有 claimed/claiming 守卫）。
- 测试：`battle.test.ts` t533 键盘放弃用例；`me.test.ts` / `endgame.test.ts` / `mail_claim_guard.test.ts` t533 用例；
  新增 `laiyipao/miniapp/src/pages/R580.nativeButtonKeyboardA11y.contract.test.ts`。

## 4. 验证

- RED（反向应用源码补丁后）：4 failed | 164 skipped。
  battle：「同一次按键的 keyup 不得直接放弃: expected "vi.fn()" to not be called at all, but actually been called 1 times [77]」；
  me / endgame / mail：「expected undefined to be 'button'」。R580 单独跑：3 failed。
- GREEN：5 个测试文件 168 passed。
- `pnpm type-check`、`pnpm run lint`、`pnpm run a11y:check` 通过（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）。
- 全量 `pnpm test`：332 文件通过 | 1 跳过（333）；2918 用例通过 | 2 跳过（2920）。

## 5. 遗留风险

- `uni-button` 仍是自定义元素：补 role/tabindex 后键盘可达，但这是 Web 语义层的最小修复；改成真正可聚焦的原生 button 需要改组件结构，超出本次最小改动。
- 吞 keyup 依赖平台把弹层确认映射在 keyup 上；若平台改为 keydown 触发确认，需另测。
- 未在真机 / 微信小程序端验证（本项目仅 H5 构建）。
