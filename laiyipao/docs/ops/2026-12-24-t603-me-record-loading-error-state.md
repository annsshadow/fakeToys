# t618 修复「我的」页记录/星级加载失败伪装成空态

## 1. 背景与问题证据
- t584 巡检候选 3：`laiyipao/miniapp/src/pages/me/me.vue` 的六类记录（挑战、被挑战、战报、购买、兑换、订单）与累计星级在接口失败时只 `catch` 置空/吞错，页面分别渲染「还没有任何记录」或 `0 / N 星` + 0% 环，把「加载失败」伪装成「确实没有数据」，玩家无法区分也无页内重试入口。
- 既有范式：`laiyipao/miniapp/src/pages/me/me.vue` 已有 `defensesLoadError` + `role="alert"` + 重试按钮（`me.vue:249-255`、`:1546`），`t470` 在五图鉴页统一 `LoadErrorCard`；`me.vue` 记录/星级侧缺少同等诚实失败态。
- 契约约束：`laiyipao/miniapp/src/styles/r4SecondaryPages.contract.test.ts:56` 禁止模板中出现裸「暂无数据」或「加载失败(?!：)」；`laiyipao/miniapp/src/test/me_defense_challenges_feature.test.ts:54` 提取 `onShow` 花括号块并要求字面 `loadDefenseChallengeHistory(),`；inScope 仅 `laiyipao/miniapp/src/pages/me/` 与本台账，禁止改这两份契约测试。

## 2. 根因与方案
- 根因：记录/星级加载函数 catch 只写 `recordsLoadError` / `starsLoadError` 日志态，既没有统一 in-flight 守卫，也没有把错误聚合上屏；模板仍按空数组与默认 `totalStars=0` 渲染。
- 最小方案（不新增业务规则、不改接口/后端）：
  1. `me.vue:1231` 新增 `withRecordsGuard(makeRequests: () => Promise<unknown>[])`：在途守卫 `retryingRecords` 通过后才求值并 `await Promise.all(makeRequests())`，清旧错误态、finally 复位在途态；`loadRecords()` 与 `onShow` 均传工厂 `() => [...]`，复用同一组七项请求（六类记录 + `loadStars()`），保证 `onShow` 块仍含字面 `loadDefenseChallengeHistory(),`。
  2. `me.vue:165-174` 新增 `role="alert"` 错误卡（「部分数据加载失败：」+ 记录/星级各自原因 + 「这不代表没有数据」+ `.records-load-error-retry` 按钮，click/Enter/Space 走 `loadRecords()`，带 `aria-disabled` 与在途文案）；`me.vue:138` 星级行在 `starsLoadError` 时显示「累计星级加载失败：可重试」并隐藏假 0 星与 0% 环；KPI 摘要在 `starsLoadError` 时显示「累计星级加载失败：」。
  3. 文案满足 `r4SecondaryPages.contract.test.ts` 的「加载失败：」冒号要求（含注释改为「加载出错」避免正则扫到裸文案）。

## 3. 改动清单（仅 laiyipao/）
- `laiyipao/miniapp/src/pages/me/me.vue`：
  - `:22`、`:138`、`:164-174`：星级失败提示与「部分数据加载失败：」`role=alert` 错误卡/重试按钮；
  - `:897`、`:900-905`：`recordsLoadError` / `starsLoadError` / `retryingRecords` / `loadingRecords` 状态与 `noRecordsYet` 排除错误态；
  - `:1230-1256`：`withRecordsGuard` 工厂守卫与 `loadRecords()`；
  - `:1872-1882`：`onShow` 显式调用 `withRecordsGuard(() => [loadChallengeHistory(), loadDefenseChallengeHistory(), ...])`。
- `laiyipao/miniapp/src/pages/me/me.test.ts`：mock 工厂补齐 7 个记录/星级 API 的 `vi.fn()` 与 beforeEach 默认空表；新增 2 条 t618 RED→GREEN 用例（:813 记录失败 role=alert/不显示「还没有任何记录」/重试并发守卫/成功后恢复真空气态；:846 星级失败不显示 `0 / N 星` 与 0% 环/成功后读数恢复）。
- 本台账：`laiyipao/docs/ops/2026-12-24-t603-me-record-loading-error-state.md`。

## 4. 验证结果
- RED（未改 `me.vue`，仅加测试）：`npx vitest run src/pages/me/me.test.ts --config vitest.config.ts` → `2 failed | 34 passed (36)`，两条失败均命中「不得显示假空态/假 0 星」断言。
- 中途定向失败与修正：
  - 旧断言固定 `myChallengeHistory` 调用 2 次，与 mount 自动 onShow + 手动 onShow + 重试共 3 次冲突 → 改为记录 `calls` 前值并断言 `calls + 1`；KPI 区在 `store.buildRating` 为空时不渲染，去掉「累计 2/3 星」断言，保留「累计星级 2 / 3（67%）」与 `.star-ring`；真空气态断言前切 `(wrapper.vm as any).meTab = 'records'`。
  - `let finishRetry!: (value: any) => void` 导致 `TS2554`，改为 `() => void`。
  - 全量测试暴露两处既有契约冲突：`r4SecondaryPages.contract.test.ts` 裸「加载失败」正则命中模板注释与缺冒号文案；`me_defense_challenges_feature.test.ts` 要求 onShow 字面 `loadDefenseChallengeHistory(),`。按上文方案适配后全绿。
  - 在途重入守卫首轮失败：`me.test.ts:836` `expected "vi.fn()" to be called 2 times, but got 3 times`。根因 `withRecordsGuard(Promise[])` 在守卫前已求值七个请求；改为 `() => Promise[]` 工厂后，连续两击只发一次请求。
- GREEN（最终）：
  - 定向 + 两条关联契约：`cd laiyipao/miniapp && npx vitest run src/pages/me/me.test.ts src/styles/r4SecondaryPages.contract.test.ts src/test/me_defense_challenges_feature.test.ts --config vitest.config.ts` → `3 passed (3)` 文件、`53 passed (53)` 用例。
  - 合同 verify（`cd laiyipao/miniapp && npx vitest run src/pages/me/me.test.ts src/pages/R578.meKeyboardA11y.contract.test.ts src/pages/R580.nativeButtonKeyboardA11y.contract.test.ts --config vitest.config.ts && npm run type-check`）+ `npm run lint` + `npm run a11y:check` + `pnpm test` 全过（`a11y:check` OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）。
  - 全量 `pnpm test`：`332 passed | 1 skipped (333)` 文件、`2934 passed | 2 skipped (2936)` 用例，exit 0。

## 5. 遗留风险与边界
- `withRecordsGuard` 仅保护记录/星级七项请求，不覆盖 `loadDefenses()`（已有独立 `defenseLoadSeq` 守卫与 `defensesLoadError` 卡片）；重试按钮在途重复点击不会并发发请求。
- 若账号确有记录但服务端持续不可用，页面始终展示 `role=alert` 错误与原因，不会退回「还没有任何记录」，由玩家点击重试恢复；未做真机浏览器走查，验收基于 jsdom 挂载、全量 vitest 与静态门禁。
- 未改后端、接口字段、r99/r100/R574 排除项语义与既有契约测试。
