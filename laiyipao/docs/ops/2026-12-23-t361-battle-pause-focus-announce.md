# t361：laiyipao 焦点可见性与关键操作状态播报专项

- 任务：t361
- 目录：laiyipao/miniapp

## 1. 问题

延续 t347/t354 的键盘可达修复，本轮专项审计「可视焦点」与「动态状态播报」，逐项核对后只有一处真实缺口：

| 维度 | 审计结果 | 证据 |
| --- | --- | --- |
| 焦点可见性 | 无缺口 | `src/styles/common.css:919-931` 已有全局 `:where(a,button,input,textarea,select,[tabindex]):focus-visible` 双环（3rpx accent outline + offset 2rpx + 深色 box-shadow）；全仓无页面级 `outline:none` 覆盖（唯一 `outline:none` 在 `common.css:339` 输入框，另有替代反馈） |
| 播报覆盖 | 基本完整 | 全仓 79 处 `aria-live`/`role=status`/`alert`/`aria-busy`；战斗页结算在途（`battle.vue:500`）、开局在途（`battle.vue:672`）、反应 feed（`battle.vue:73`）均有播报；商城/签到/我的页加载与错误态均有覆盖 |
| 焦点陷阱/归还 | 唯一缺口：战斗暂停遮罩 | `battle.vue:221-232` 暂停按钮 `v-if="!settled && !paused"` 在暂停瞬间被卸载 → 焦点掉到 body；`battle.vue:258-273` 遮罩无 `role=status`/`aria-live`、不聚焦「继续战斗」、恢复后不归还焦点、无 ESC 恢复 |

对照：同页图例（R73）与时间线抽屉（R103）都已做「打开移入、关闭归还」的焦点闭环，暂停遮罩是唯一遗漏；
切后台自动暂停（`onHide` → `doPause('hide')`）回前台时，读屏用户也拿不到「已暂停」的状态播报。

## 2. 依据

- 暂停按钮被 `v-if` 卸载后，浏览器把焦点移到 `document.body`，键盘用户无法直接 Tab 回「继续战斗」以外的控件，
  且恢复后没有可预期的焦点位置。
- 遮罩是纯状态层，不是对话框：不需要焦点陷阱，但需要 `role=status` + `aria-live=polite` 播报「已暂停」，
  并在玩家主动暂停时把焦点交给唯一的主操作「继续战斗」。
- 图例/抽屉会以 `doPause()` 代暂停：它们各自已有焦点管理（打开移入、关闭归还），暂停遮罩此时**不得**抢焦点，
  否则关闭图例后焦点会落到遮罩而不是原来的 help-chip。
- ESC 是 H5 上关闭遮罩的通用习惯；图例或抽屉打开时 ESC 归它们处理，遮罩不拦截。

## 3. 改动

`laiyipao/miniapp/src/pages/battle/battle.vue`（模板 + 脚本，调用点 `doPause()`/`doResume()` 字面量保持不变）：

- 暂停按钮：加 `ref="pauseBtnRef"`。
- 暂停遮罩：加 `role="status" aria-live="polite" aria-atomic="true" @keydown.esc="onPauseEsc"`；
  「继续战斗」加 `ref="pauseGoRef"`。
- 脚本：新增 `pauseBtnRef`/`pauseGoRef`、`pauseFocusReturn`、`focusViewRef(el)`、`onPauseEsc()`；
  `doPause` 里 `userPause = reason === 'user' && !helpVisible && !reactionTimelineVisible`，
  仅 `userPause` 时 `nextTick` 聚焦继续按钮；`doResume` 只在 `pauseFocusReturn` 为真时把焦点还给暂停按钮。

`laiyipao/miniapp/src/pages/battle/battle.test.ts`：

- 新增 `attachForFocus(wrapper)`（把挂载根节点放进 `document.body`，否则 jsdom 的 `focus()` 不生效）。
- 新增 3 条 t361 用例：①暂停 → 遮罩 `role=status`/`aria-live=polite` 且焦点在 `.pause-go`，恢复 → 焦点回 `.pause-btn`；
  ②遮罩 ESC 恢复战斗；③图例代暂停不抢焦点，关闭图例仍归还 `.help-chip`。

## 4. 验证

- RED（修复前）：`pnpm --dir laiyipao/miniapp test src/pages/battle/battle.test.ts -t "t361"` → **2 failed | 1 passed | 113 skipped**
  （失败：遮罩无 `role=status`；ESC 未恢复）。
- GREEN（修复后）：同命令 → **3 passed | 113 skipped**，exit 0。
- 静态门禁（全部 exit 0）：`type-check`、`type-check:test`、`lint`、`a11y:check`
  （`[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`）。
- 全量 `pnpm --dir laiyipao/miniapp test`：**322 个测试文件通过 + 1 跳过（共 323）；2855 个用例通过 + 2 跳过（共 2857）**，exit 0。

## 5. 遗留风险

- jsdom 只能证明焦点归属与 ARIA 结构；真实读屏软件（NVDA/VoiceOver）对 `role=status` 的播报与 Tab 顺序需真机外接键盘验证。
- 切后台自动暂停时遮罩不抢焦点（刻意），播报依赖 `aria-live`；部分读屏对「后台→前台」切换的实时区播报策略不一。
- 本仓只发布 H5（uni-app），小程序端的 `role`/`aria-*` 无副作用但也不提供同等语义。
- 其余键盘缺口（bag/shop/mastery 等）见 t354 台账的排除项说明，本轮未触碰其既有契约语义。
