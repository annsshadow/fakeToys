# t553 战斗页「返回关卡」在无上一页时是死按钮

## 1. 问题

H5 刷新或深链直达战斗页时页面栈长为 1。`laiyipao/miniapp/src/pages/battle/battle.vue` 的「返回关卡」与放弃成功后的跳转都直接调用 `uni.navigateBack()`，而 H5 的 `navigateBack` 就是 `router.go(-delta)`（`laiyipao/miniapp/node_modules/@dcloudio/uni-h5/dist/uni-h5.es.js:22471-22489`）：没有上一页就没有目标，点击毫无反应（死按钮）。

- 入口按钮：`battle.vue:668-670`（开始失败页「返回关卡」）、`battle.vue:701-703`（结算面板「返回关卡」）。
- 跳转：`backToStage()`（`battle.vue:2422-2424`，经 `guardedNav`）与放弃成功分支 `setTimeout(() => uni.navigateBack(), 800)`（`battle.vue:2577-2580`）。
- 复现：H5 直接打开或刷新 `/pages/battle/battle?level=N`（onLoad 会从本地 token 快照恢复战斗），打完或失败后点「返回关卡」→ 页面不动；放弃成功后也会停在已清 token 的战斗页。

## 2. 依据

- `laiyipao/miniapp/src/pages/me/me.vue:795-805` 已有同判据先例：`canGoBack = getCurrentPages().length > 1`，栈长 1 时不渲染返回按钮（注释明确写出 H5 刷新后返回无目标）。
- `getCurrentPages()` 是 uni-app 全局函数；测试桩在 `laiyipao/miniapp/src/test/uni-mock.ts:94-97`（默认空栈）。
- 战斗页不能用「隐藏按钮」：结算/失败页的返回是离开该页的主要出口，隐藏会让玩家无路可走；栈长 1 时应 `reLaunch` 到关卡页。

## 3. 改动

- `laiyipao/miniapp/src/pages/battle/battle.vue`
  - 新增 `canNavigateBack()`：`getCurrentPages().length > 1`，try/catch 兜底 false（与 me.vue 同判据）。
  - 新增 `leaveBattlePage()`：能返回则 `uni.navigateBack()`，否则 `uni.reLaunch({ url: '/pages/stage/stage' })`。
  - `backToStage()` 改为 `guardedNav(() => leaveBattlePage())`（保留 t500 导航单飞）。
  - 放弃成功的 800ms 跳转改为 `leaveBattlePage()`。
- `laiyipao/miniapp/src/pages/battle/battle.test.ts`
  - 新增「t553 栈长 1 时『返回关卡』改为 reLaunch 到关卡页」：`getCurrentPages` 桩返回 1 页，点击后断言不调 `navigateBack`、调 `reLaunch({ url: '/pages/stage/stage' })`。
  - 新增「t553 栈长 1 时放弃成功后的跳转同样回关卡页」：结算失败兜底 → 放弃成功 → 850ms 后断言 `reLaunch`。
  - 既有两处「返回关卡」用例（:520-522、:1096-1112）显式桩两页栈，继续钉住正常返回路径。

## 4. 验证

- RED（battle.vue 还原到 HEAD）：`pnpm vitest run src/pages/battle/battle.test.ts -t t553` → **2 failed | 119 skipped (121)**，两条新用例均失败。
- GREEN（修复后）：`pnpm vitest run src/pages/battle/battle.test.ts` → **121 passed (121)**。
- 静态门禁：`pnpm type-check`、`pnpm run lint` 通过；`pnpm run a11y:check` → `[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`。
- 全量：`pnpm test` → **332 files passed | 1 skipped (333)；2921 tests passed | 2 skipped (2923)**。

## 5. 遗留风险

- 判据以 `getCurrentPages()` 为准；H5 与小程序对栈的实现差异只在真实环境可验证，单测里用桩覆盖。栈长 1 时 `reLaunch` 会清栈，从分享落地页直达战斗的玩家返回后落在关卡页而非落地页——这是有意的取舍（无目标的返回比多一层跳转更糟）。
- 只处理战斗页；其它页面若有同类直接 `navigateBack()` 需另行排查（me.vue 已是正确先例）。
