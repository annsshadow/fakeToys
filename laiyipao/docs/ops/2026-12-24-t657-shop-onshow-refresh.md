# t657：shop.vue onShow 回场刷新钱包与限次进度

日期：2026-12-24
任务：t657（t640-3）；attempt `cbe5825d-5f89-496a-a389-9b564d532eb1`
范围：仅 `laiyipao/`

## 1. 背景与问题
`laiyipao/miniapp/src/subPackages/extra/pages/shop/shop.vue` 仅 `onMounted` 调 `load()`，无 `onShow`。从背包等页返回商城时复用实例，钱包余额与商品 `bought_today` 限次进度仍停留在进入时的旧读数。

## 2. 根因
商城页面加载入口只在挂载时执行一次；直接加 `onShow(() => load())` 会在首屏 `onMounted`+`onShow` 同时到达时双请求。既有 `load()` 内已有 `loadSeq`/`walletSeq` 并发序号守卫，可安全复用。

## 3. 改动（精确路径）
- `laiyipao/miniapp/src/subPackages/extra/pages/shop/shop.vue`：`:194` 从 `@dcloudio/uni-app` 导入 `onShow`；`:554-562` 新增 `let initialLoadDone = false` + `onShow(() => { if (initialLoadDone) void load() })`，`onMounted` 在 `await store.login(); await load()` 后置 `initialLoadDone = true`。`loadSeq`/`walletSeq` 未改。
- `laiyipao/miniapp/src/subPackages/extra/pages/shop/shop.test.ts`：导入 `triggerUniHook`，新增 2 条用例——① 返回触发 onShow 后 `fetchShop` 与 `fetchWallet` 各多一次（login 自身的 fetchWallet 按首屏后实际调用数为基线），`.wallet-bar .res-pill .mono` 290→77、第一条 `.limit-text`「今日已购 0/3」→「今日已购 2/3」；② 首屏 onMounted+onShow 仅一次商城请求，后续 onShow 正常刷新。

## 4. 验证
- RED（未改 `shop.vue`）：`2 failed | 19 passed (21)`，均 `expected "vi.fn()" to be called 2 times, but got 1 times`。
- GREEN：合同两条 verify 命令 exit 0；定向 `src/subPackages/extra/pages/shop` 21 用例通过；`npm run lint`、`npm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）、全量 `pnpm test` **335 文件通过 | 1 跳过（336）；2945 用例通过 | 2 跳过（2947）**。
- 分组提交仅 laiyipao/：`test` / `fix` / `docs` 三笔（哈希见任务报告）。

## 5. 遗留风险
- `initialLoadDone` 仅在 `onMounted` 正常末尾置位；首屏失败沿用页面现有错误态/重试入口。
- 返回时 `onShow` 为 fire-and-forget，但 `loadSeq`/`walletSeq` 保证陈旧响应不覆盖更新的购买重拉或后续返回请求。
- 未做真机浏览器走查；验收基于 jsdom 挂载、全量 vitest 与静态门禁。
