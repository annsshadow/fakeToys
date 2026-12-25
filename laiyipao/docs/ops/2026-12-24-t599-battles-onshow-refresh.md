# t599 修复 battles 返回复用实例后 KPI 与 r20 效率陈旧

## 1. 背景与问题证据
- t584 巡检候选 2：`laiyipao/miniapp/src/pages/battles/battles.vue` 原来只在 `onMounted` 里执行 `await reload(); void loadR20Efficiency()`（HEAD 约 :1115-1119），没有 `onShow`。
- uni-app 从战斗页/验真页 `navigateBack` 返回战报页时复用同一个页面实例，不会重跑 `onMounted`；玩家刚打完一局回来，顶部 `r3-kpi`（漏杀比/场次/均分）、`r3-ai`（AI 防守诊断）、`filter-count` 与 `r20-efficiency-trend`（全量效率趋势、`r20Ai` 结论）仍是离开前的旧读数，需要手动切筛选或重进页面才更新。
- 既有范式：`laiyipao/miniapp/src/pages/index/index.vue:759-770` 用 `annLoadedOnce` 门闸区分「首进 onShow（早于 onMounted）」与「返回 onShow」；`signin.vue` t578 同样用 `initialLoadDone` 在首拉完成后置位，再在 onShow 中按登录态重拉。
- 测试缺口：`laiyipao/miniapp/src/pages/battles/battles.test.ts` 原先未引入 `triggerUniHook`、mock 中也没有 `fetchBattleEfficiency`，没有任何用例验证 onShow 返回刷新与首屏不重复请求。

## 2. 根因与方案
- 根因：页面只订阅了首次挂载生命周期 `onMounted`，缺少 uni-app 页面重新可见的 `onShow` 刷新；同时首进顺序为 onShow → mounted，若直接无条件在 onShow 重拉，首屏会与 onMounted 各拉一次造成双请求。
- 最小方案（不新增业务规则、不改接口/后端）：
  1. `battles.vue:393` 引入 `onShow`。
  2. `battles.vue:1115-1134` 增加模块内门闸 `let initialLoadDone = false`：`onMounted` 在 `store.loggedIn` 为假时先 `await store.login()`，随后 `await reload()` 与 `await loadR20Efficiency()`（原为 `void`，改为 `await` 确保首屏两个请求都落定后再开闸，避免首屏 r20 在途时 onShow 再发一次 r20），最后置 `initialLoadDone = true`。
  3. `onShow` 回调：`if (!initialLoadDone || !store.loggedIn) return`；否则 `void reload()` + `void loadR20Efficiency()`。
  4. 列表防陈旧直接复用既有 `reload()` 内的 `listReqSeq`（每次递增，旧响应 `if (seq !== listReqSeq) return`），未另造规则。
- 首屏首进 onShow 发生在 `initialLoadDone` 置位前，直接返回；从战斗/验真页返回时门闸已开且处于登录态，两个请求均重发。未登录时 onShow 不发请求。

## 3. 改动清单（仅 laiyipao/）
- `laiyipao/miniapp/src/pages/battles/battles.vue:393`：`import { onLoad, onShow } from '@dcloudio/uni-app'`。
- `laiyipao/miniapp/src/pages/battles/battles.vue` 的 `onMounted` / `onShow` 门闸段：新增 `initialLoadDone` 门闸、`onMounted` 等待首拉完成后开闸、`onShow` 登录态重拉 `reload()` 与 `loadR20Efficiency()`（含 t599 注释）；t605 起 `loadR20Efficiency()`（`battles.vue:1059-1098`）增加 `r20ReqSeq` 请求序号守卫，仅最新序号可写 `r20Efficiency` / `r20Error`。
- `laiyipao/miniapp/src/pages/battles/battles.test.ts:16,34,60`：引入 `triggerUniHook`、mock 工厂补 `fetchBattleEfficiency: vi.fn()`、`beforeEach` 默认 `mockResolvedValue(undefined as any)`（保持旧用例不渲染 r20 卡）。
- `laiyipao/miniapp/src/pages/battles/battles.test.ts:650-804`：t599 describe 共六条用例——① mount 后改战报为 2 场、改效率为 80.0%/0.4，触发 onShow 后断言请求各 2 次、`共 2 场`、`2 场 · 均分 667`、漏杀比 `34%`、`2 场共漏 12/35 只（34%）`、r20 行与 AI 结论刷新且不含旧 `65.0%`；② 冷启动首进 onShow（`store.loggedIn` 初值 false）早于 onMounted 完成时只各拉 1 次；③ 未登录返回 onShow 不重拉且 KPI 保持旧值；④（t605 / t601-F1）暖启动已登录：`mountPage(Battles, (store) => { store.loggedIn = true })` 后、`flushPromises` 前立即 `triggerUniHook(wrapper.vm, 'onShow')`，断言 `myBattleHistory` 与 `fetchBattleEfficiency` 各只调用 1 次且列表（`.battle-row` 1 条）、KPI（`1 场 · 均分 1234`）与 r20 行（`命中率 65.0%`）正常渲染——**只有这条暖启动用例能区分 `initialLoadDone` 门闸**，原 ② 会被 `!store.loggedIn` 拦下；⑤（t605 / t601-F2）连续两次 onShow 时旧 r20 响应后到不得覆盖新值（新请求 80.0%/0.4 不被旧请求 10.0%/9.9 覆盖）；⑥ 旧 r20 成功响应晚于新请求失败时不得清掉失败态（仍显示「效率数据加载失败，稍后重试」，不写旧数据）。
- 本台账：`laiyipao/docs/ops/2026-12-24-t599-battles-onshow-refresh.md`。

## 4. 验证结果
- RED（t599 初次，仅改测试、未改 `battles.vue`）：`cd laiyipao/miniapp && npx vitest run src/pages/battles/battles.test.ts --config vitest.config.ts` → `1 failed | 18 passed (19)`；唯一失败为 t599 主用例 `AssertionError: expected "vi.fn()" to be called 2 times, but got 1 times`（onShow 未重拉 `myBattleHistory`）。当时「首屏不重复」用例实际是冷启动未登录路径（`store.loggedIn` 初值 false），即使撤掉 `!initialLoadDone` 也会被 `!store.loggedIn` 拦下，**不能区分门闸**；t601 F1 指出后，t605 已补 ④ 暖启动已登录用例锁定该分支。
- RED（t605 追加 F2 两条 r20 竞态用例后、加 `r20ReqSeq` 之前）：`cd laiyipao/miniapp && npx vitest run src/pages/battles/battles.test.ts --config vitest.config.ts` → `2 failed | 20 passed (22)`；⑤ 旧响应 10.0% 覆盖新值 80.0% 失败，⑥ 旧成功响应清掉「效率数据加载失败，稍后重试」失败。加 `r20ReqSeq` 后两条转绿。
- 门闸变异（t605 / t601-F1 反证）：临时仅把 `battles.vue` 的 `onShow` 守卫改为 `if (!store.loggedIn) return`（只撤 `!initialLoadDone`，保留 `r20ReqSeq`）→ `1 failed | 21 passed (22)`，唯一失败为 ④ 暖启动用例 `AssertionError: expected "vi.fn()" to be called 1 times, but got 2 times`（`battles.test.ts:738`，`myBattleHistory`）；从备份恢复 `battles.vue` 后重新执行合同 verify 命令通过。
- GREEN（t605 最终合同 verify 命令）：`cd laiyipao/miniapp && npx vitest run src/pages/battles/battles.test.ts --config vitest.config.ts && npm run type-check` → 定向 `1 passed (1)` 文件 / `22 passed (22)` 用例，`vue-tsc --noEmit -p tsconfig.json` exit 0，整条命令 exit 0。
- 关联战报测试（t605 最终）：`cd laiyipao/miniapp && npx vitest run src/pages/battles --config vitest.config.ts` → `10 passed (10)` 文件 / `61 passed (61)` 用例（含 `battles_r20_efficiency.test.ts`、`battles_efficiency_retry.test.ts`、`battles_load_error.test.ts`、`advice_action.test.ts` 等）。
- 静态门禁（`laiyipao/miniapp` 下）：`npm run lint` exit 0；`npm run a11y:check` exit 0（`[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`）；`npm run type-check` exit 0（见上）。
- 全量测试（t605 最终）：`cd laiyipao/miniapp && pnpm test` → `332 passed | 1 skipped (333)` 文件、`2932 passed | 2 skipped (2934)` 用例，exit 0。

## 5. 遗留风险与边界
- `loadR20Efficiency()` 的 r20 乱序风险已在 t605 修复：原实现无请求序号守卫，t601 F2 独立探针已复现（连续两次 onShow，旧请求 10.0% 后到覆盖新请求 80.0%）；触发路径为 onShow 可连续触发（快速切走/返回或前后台切换），或首屏 onMounted 与返回 onShow 的请求在未落定时重叠。现以 `r20ReqSeq` 仅允许 `seq === 最新序号` 的响应写 `r20Efficiency`，仅最新序号 catch 才置 `r20Error = true`；旧请求成功晚到不会覆盖新值，旧请求失败晚到不会清掉最新请求的失败态。列表侧仍由 `reload()` 既有 `listReqSeq` 保证陈旧响应丢弃。
- 为防首屏双请求，`onMounted` 改为 `await loadR20Efficiency()` 后才置 `initialLoadDone`。若首屏 r20 请求长时间悬挂，期间 onShow 不会触发刷新（首屏请求自身仍未返回）；网络恢复/请求落定后门闸打开，后续返回恢复刷新。`reload()` 与 `loadR20Efficiency()` 内部均自行 catch，不会把拒绝抛成未处理异常。
- 未改后端、接口字段、r20 诊断口径与既有页面结构；未做真机浏览器走查，验收基于 jsdom 挂载、全量 vitest 与静态门禁。
