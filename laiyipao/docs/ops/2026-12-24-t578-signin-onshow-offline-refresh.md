# t578 修复 signin 离线收益返回重入陈旧

## 1. 背景与问题证据
- t574 候选 1（t560 候选 2，确认真实且最高价值）：`laiyipao/miniapp/src/subPackages/extra/pages/signin/signin.vue:600-606` 仅 `onMounted` 并发 `loadCalendar/loadStatus/load/loadOfflineReward`，无 `onShow`。
- `:593-595 r5GoTask` 通过 `uni.navigateTo` 去首页后返回同一签到实例（或切后台再回前台），`onMounted` 不重跑；`:14` KPI、`:579 r5AiSignin`、`:115-152` 离线收益卡均读 `offlineReward?.coin ?? 0`，`:400-408 loadOfflineReward` 的 catch 只写 `offlineLoadError`，不清旧金币。
- 对照 `laiyipao/miniapp/src/pages/stage/stage.vue:889-897` 已在 `onShow` 中按 `starsLoaded` 调 `refreshStars()`，同类返回重入刷新在 signin 缺失。
- 后果：离线收益被领取/过期/其他页改变后仍显示陈旧 600 金币与旧 AI 建议，或失败时保留旧余额盖住错误提示；玩家可能重复点击或误判可领金额。

## 2. 根因与方案
- 根因：页面生命周期只覆盖首次挂载；加载函数无请求序号守卫，返回重入的并发响应可能串写。
- 最小方案：
  1. 从 `@dcloudio/uni-app` 引入 `onShow`，新增 `initialLoadDone` 闸门：`onMounted` 首拉完成后置 true；首次 `onShow` 由 `onMounted` 负责（不重复拉日历/任务、不弹额外 toast），后续 show 且 `store.loggedIn` 时只重拉 `loadOfflineReward()` 与 `loadStatus()`。
  2. `loadOfflineReward` 与 `loadStatus` 各加自增请求序号 `offlineLoadSeq` / `statusLoadSeq`，旧响应晚到不得覆盖新值。
  3. `loadOfflineReward` catch 中清空 `offlineReward.value = null` 再写 `offlineLoadError`，使失败时卡片显示可读错误并保留「重试」按钮，KPI/AI 建议同步归零。

## 3. 改动清单（仅 laiyipao/）
- `miniapp/src/subPackages/extra/pages/signin/signin.vue`：import `onShow`；`loadStatus`/`loadOfflineReward` 序号守卫；失败清旧金币；`onShow` 返回重入刷新离线收益与签到状态。
- `miniapp/src/subPackages/extra/pages/signin/signin.test.ts`：新增 3 条 t578 用例（陈旧 600→0 + 签到状态同步 + 日历/任务不重复拉；onShow 失败上屏 offlineLoadError 且按钮重试恢复 120；先发旧响应晚到不覆盖新余额）。
- 本台账。

## 4. 验证结果
- RED（改组件前）：`signin.test.ts` 2 failed | 29 passed (31)，失败点为 onShow 未触发刷新、offlineLoadError 未上屏。
- GREEN：`signin.test.ts` 32 passed (32)（含并发串写回归）。
- 静态门禁：`pnpm type-check`、`pnpm run lint`、`pnpm run a11y:check`（`[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`）全通过。
- 全量测试：`pnpm test` 332 文件通过 | 1 跳过（333）、2925 用例通过 | 2 跳过（2927）。

## 5. 遗留风险与边界
- `loadCalendar` / `load()`（任务列表）在返回重入时仍不重拉：日历为服务端静态配置、任务在页内签到/领取后会自行刷新，故意限制 onShow 范围以避免重复弹提示与无谓请求；若后续出现跨页改动任务态的场景可单独扩展。
- `store.refreshWallet()` 内部吞掉 `/wallet` 失败属既有契约，本任务未扩大改动。
- 未做真机浏览器走查，验证基于 jsdom 挂载 + 全量契约测试。
