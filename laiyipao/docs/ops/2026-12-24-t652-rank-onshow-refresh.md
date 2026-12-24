# t652：rank.vue onShow 返回排行榜页刷新榜单与 myRank

日期：2026-12-24
任务：t652（t640-2）；attempt `47e2ff39-df0e-46cf-b2b7-1ca1bbf72d28`
范围：仅 `laiyipao/`

## 1. 背景与问题
`laiyipao/miniapp/src/subPackages/extra/pages/rank/rank.vue` 仅 `onLoad` 设深链 tab、`onMounted` 首次 `load()`，没有 `onShow`。从其它页面（如战斗/个人页）返回排行榜时复用实例，榜单与 `myRank` 保持进入时的旧读数。

## 2. 根因
排行榜加载入口只在挂载时调用一次，`onShow` 未接刷新；直接加 `onShow(() => load())` 会在首屏 `onLoad`/`onMounted`/`onShow` 同时到达时产生双请求。现有 `load()` 内已有 `loadSeq` 陈旧响应丢弃守卫，可安全复用。

## 3. 改动（精确路径）
- `laiyipao/miniapp/src/subPackages/extra/pages/rank/rank.vue`：
  - `:146` 从 `@dcloudio/uni-app` 增导入 `onShow`（`onMounted` 仍来自 `vue`，未重复导入）。
  - `:370-378` 新增 `let initialLoadDone = false` + `onShow(() => { if (initialLoadDone) void load() })`；`onMounted` 末尾 `await load()` 后置 `initialLoadDone = true`。返回时仅重拉当前 `curType`，不改 `onLoad` 的 `?type=` 深链选中逻辑。
- `laiyipao/miniapp/src/subPackages/extra/pages/rank/rank.test.ts`：新增 2 条用例——① 返回触发 `onShow` 后 `fetchLeaderboard`/`fetchMyRank` 各 2 次，`.rank-count` 与 `.my-rank-no` 更新为新读数；② 首屏 `onLoad({type:'stage'})+onMounted+onShow` 仅 1 次请求且保持 stage tab，之后返回按 stage 重拉。

## 4. 验证
- RED（未改 `rank.vue`）：`2 failed | 20 passed (22)`，两条均 `expected "vi.fn()" to be called 2 times, but got 1 times`。
- 期间一次导入误写 `onMounted` 到 `@dcloudio/uni-app` 触发 TS2300/TS2305，已修正为仅导入 `onShow`。
- GREEN：合同两条 verify 命令 exit 0；定向 `src/subPackages/extra/pages/rank` 22 用例通过；`npm run lint`、`npm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）、全量 `pnpm test` **335 文件通过 | 1 跳过（336）；2943 用例通过 | 2 跳过（2945）**。
- 分组提交仅 laiyipao/：`test` / `fix` / `docs` 三笔（哈希见任务报告）。

## 5. 遗留风险
- `initialLoadDone` 在 `onMounted` 正常末尾置位；若首次登录或 `load()` 抛错，则 `onShow` 不自动重拉（与既有首屏失败语义一致，页面有重试入口）。
- 返回时 `onShow` 为 fire-and-forget，但 `load()` 内 `loadSeq` 保证陈旧响应不覆盖更新的切 tab 或后续返回请求。
- 未做真机浏览器走查；验收基于 jsdom 挂载、全量 vitest 与静态门禁。
