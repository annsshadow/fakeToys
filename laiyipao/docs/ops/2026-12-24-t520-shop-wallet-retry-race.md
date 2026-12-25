# t520 shop.vue retryWallet 与 load 的钱包写入竞态

## 问题

t512 给 `load()` 加了 `loadSeq`，但 `retryWallet()`（`laiyipao/miniapp/src/subPackages/extra/pages/shop/shop.vue:229-242`）
直接调 `fetchWallet`，不在序号体系内。两者并发交错时：

- 重试先成功（60），随后首次 load 的钱包旧响应（100）到达 → `wallet` / `store.wallet` 被覆盖回旧值；
- 重试失败点亮错误，随后 load 的钱包成功旧响应到达 → 错误提示被清掉、余额被旧值覆盖。

## 依据

- t512 遗留记录（本任务描述）与 t512 台账「遗留风险」。
- 同一页面已有的 `loadSeq` 模式（t504-3）：只让最后一次发起的请求写状态。

## 改动

- `shop.vue:222-223` 新增 `let walletSeq = 0`（钱包写入序号，load 与 retryWallet 共用）。
- `shop.vue:391` `load()` 在发起 `fetchWallet` 时 `const wseq = ++walletSeq`；`:434-446` 的
  `walletError` / `wallet` / `store.wallet` 写入统一放在 `if (wseq === walletSeq)` 内。
- `shop.vue:231` `retryWallet()` 入口 `const seq = ++walletSeq`；await 成功与 catch 分支都先
  `if (seq !== walletSeq) return` 再写 `wallet` / `store.wallet` / `walletError`。
- 新增 `laiyipao/miniapp/src/subPackages/extra/pages/shop/shop_wallet_retry_race.test.ts` 两条用例：
  ① 重试失败后，首次 load 的钱包成功旧响应到达，不得清掉错误提示或把余额写成 100；
  ② 重试先成功（60），首次 load 的旧响应（100）后到，余额条与 `store.wallet` 仍为 60。

## 验证

- RED（临时 stash 掉 shop.vue 的本次改动）：`shop_wallet_retry_race.test.ts` 2 failed (2)，
  分别为 `.wallet-error` 被清掉/余额被写 100 与 `expected '100' to be '60'`。
- GREEN：`pnpm vitest run src/subPackages/extra/pages/shop` → 8 文件 / 29 用例通过。
- `pnpm type-check`、`pnpm run lint`、`pnpm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）通过。
- 全量 `pnpm test`：331 文件通过 | 1 跳过（332）；2911 用例通过 | 2 跳过（2913）。

## 遗留风险

- 「最后发起者胜出」只按请求发起顺序判定，不能保证服务端返回的数据更新；与 t512 的口径一致。
- 旧响应被丢弃后不会自动重取；钱包重试按钮在 `walletRetrying` 复位后可再次点击。
- 测试里的 once mock 队列不会被 `clearAllMocks` 清掉，本文件的 `afterEach` 显式 `mockReset` 两个 API，避免用例间串味。
