# t471：结算页「再来一局」无体力预检（t465-3）

## 1. 问题

战斗结算面板的「再来一局」直接 `uni.redirectTo` 到新战斗页，不在跳转前检查体力；新战斗页 `onLoad` 扣体力时若余额不足，玩家被带到开始失败页，既看不到差额，也误以为按钮可用。t465 候选 3 要求按选关页同款门禁提前拦截并说明差额。

## 2. 依据

- `laiyipao/miniapp/src/pages/battle/battle.vue:2461-2463`（改前）：`retryLevel()` 仅 `guardedNav(() => uni.redirectTo({ url: `/pages/battle/battle?level=${levelId.value}` }))`，无预检；`:650-663` `.sheet-actions-sticky` 结算按钮同时支持 click/Enter/Space。
- `laiyipao/miniapp/src/pages/battle/battle.vue`（改前附近）：结算成功后 `await store.refreshProfile()`，钱包余额已是服务端最新值，无需额外请求。
- `laiyipao/miniapp/src/pages/stage/stage.vue:756-760`、`:832-835`：`energy < selected.value.energy_cost` 的选关页同款体力门禁；`laiyipao/miniapp/src/pages/stage/energyGateFeed.ts:23-33` 的 `energyGateFeedback(cost, energy)` 产出「体力不足：本次 ${need}，当前 ${have}，还需 ${short} 体力」。
- `laiyipao/miniapp/src/store/game.ts:93-98`、`:132-138`：`store.wallet.energy` 与 `store.levelMap.get(id)?.energy_cost`；`battle.test.ts:285-286` 测试夹具默认 energy 30、`makeLevel` 默认 `energy_cost: 6`。

## 3. 改动

- `laiyipao/miniapp/src/pages/battle/battle.vue` 引入 `energyGateFeedback`，`retryLevel()` 先按 `store.levelMap.get(levelId.value)?.energy_cost ?? 0` 与 `store.wallet.energy ?? 0` 计算门禁；`gate.blocked` 时 `uni.showToast({ title: gate.text, icon: 'none' })` 并留在结算页，不触发 `redirectTo`；通过时沿用原 `guardedNav` 跳转。
- `laiyipao/miniapp/src/pages/battle/battle.test.ts` 新增 t471 RED→GREEN 用例：结算成功后将 `store.wallet.energy` 置 2，键盘 Enter 触发「再来一局」，断言 toast 与 `energyGateFeedback(6, 2).text` 一致、`redirectTo` 未调用、结算页仍在。

## 4. 验证

- RED（改前）：`pnpm vitest run src/pages/battle/battle.test.ts` → **1 failed | 117 skipped (118)**；`expected "vi.fn()" to be called with arguments ... Number of calls: 0`（battle.test.ts:2685）。
- GREEN（改后）：同命令 **118 passed (118)**。
- 门禁：`pnpm type-check`、`pnpm run lint`、`pnpm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）通过。
- 全量：`pnpm test` → **324 文件通过 | 1 跳过（325）；2894 用例通过 | 2 跳过（2896）**。

## 5. 遗留风险

- 仅拦截前端已知 `levelMap` 中的 `energy_cost`；若服务端在结算与再来一局之间调整关卡体力或并发扣减，新战斗页 onLoad 仍须保留服务端权威校验（现有行为不变）。
- 使用 `uni.showToast` 与选关页一致，H5/小程序端 toast 展示时长由平台决定；未做真机视觉走查。
