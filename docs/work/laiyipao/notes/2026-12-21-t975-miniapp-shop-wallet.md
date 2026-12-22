# miniapp 商城钱包余额失败可见化（t975）

日期：2026-12-21
任务：t975，attempt 2 `2fcd07fa-d2c2-4239-bebf-be44e3e6900b`
来源：t971 遗留项（`docs/work/laiyipao/notes/2026-12-21-t971-miniapp-retry.md`）
「shop 钱包失败仍静默」。

## 一、取证（修前）

- `laiyipao/miniapp/src/subPackages/extra/pages/shop/shop.vue` 的 `load()`：
  商品与钱包用 `Promise.all` 并发；钱包的拒绝分支只返回
  `{ wallet: { coin: 0, gem: 0, energy: 0, keys: 0 }, ok: false }`，
  没有 toast、没有状态字段；`if (walletResult.ok)` 之外没有 else。
- 模板 `wallet-bar` 直接渲染 `wallet.gem ?? 0` 等：失败时四个胶囊都是 0，
  与「真的没币」不可分。
- 连带误导：`affordHint()` 用同一份钱包判断「余额充足 / 还差 N」，
  `r3AiShop.basis` 也把余额写进 AI 依据；不过实际下单仍以服务端为准
  （`doBuy` → `buyItem` → 失败后重拉），所以只是提示失真，不会多扣。
- 对照：商品列表失败已有 `LoadErrorCard`（t971），钱包失败没有。

分享落地页的一次性语义（`laiyipao/miniapp/src/subPackages/share/pages/share/share.vue`）：

- `handled` 在 `onLoad` 一开始就置真；重复 `onLoad`（返回再进 / 重定向回退）直接 return。
- 成功 → `redirectTo` 关卡页（页面离开）；失败 → `tip` + toast（过期/无效/网络各有文案）。
- 结论：它是一次性消费，失败后没有「重试同一分享码」的语义，保持不接入重试。

## 二、修法（最小）

`shop.vue`：

- 新增 `walletError`（失败原因）与 `walletRetrying`（重试在途）。
- `load()` 的钱包拒绝分支记录 `walletError = e.message || '请稍后重试'`；
  成功分支清空。
- 新增 `retryWallet()`：只重拉钱包（不重拉商品），成功后同步
  `store.wallet` 并清空提示；在途时忽略再次点击。
- 模板在钱包条下方加 `role="alert"` 的 inline 提示：
  `钱包余额加载失败：<原因>` + 「重试 →」（click / Enter / Space）。
- 样式只在 shop 的 scoped style 里加 `.wallet-error` / `.wallet-error-text` / `.wallet-retry`，
  不改版式。

未改：`affordHint()` 仍读钱包（提示已可见，避免扩大改动面）；分享落地页不动。

## 三、测试

`src/subPackages/extra/pages/shop/shop_wallet_retry.test.ts`：

- `fetchShop` 成功；`fetchWallet` 第一次拒绝（`钱包服务超时`）第二次成功
  `{ coin: 100, gem: 5, energy: 0, keys: 2 }`。
- 断言：出现 `.wallet-error` 且 `role="alert"`、含「钱包余额加载失败」与原因；
  点 `.wallet-retry` 后 `fetchWallet` 第 2 次被调用、提示消失、钱包条渲染
  100 / 5 / 2。
- 先红：接入前 1 failed（找不到 `.wallet-error`）；接入后 1 passed。

回归：`shop` 目录 6 个文件 18 条通过；`src/test` 下 4 个 shop 相关文件 8 条通过。

## 四、注入反证

把模板里 `.wallet-retry` 的 `@click="retryWallet"` 改成 `@click="() => {}"`：

- 结果：`shop_wallet_retry.test.ts` 1 failed。
- 还原后 `shop.vue` SHA256 前后一致：
  `F65549C396938DB63A7E4B636857D30DDC94D1B1920B909C55D1D478E873972D`。

## 五、门禁

- 定向：`npx vitest run src/subPackages/extra/pages/shop` → 6 files / 18 passed。
- `npm run type-check` → EXIT=0。
- `npm run type-check:test` → EXIT=0。
- docs-integrity：仓库根 `node scripts/check-docs-integrity.mjs` → 58 份 solutions、失效 0、
  tracked 7752、EXIT=0。

未做任何 git 操作；未触碰 `.local.keys`。
