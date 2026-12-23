# t512 shop.vue load() 旧响应覆盖新钱包

## 问题

`laiyipao/miniapp/src/subPackages/extra/pages/shop/shop.vue` 的 `load()` 没有请求序号。
load 可以并发：页面首次进入（`:535` onMounted）、购买成功后重拉（`:508`）、购买失败后重拉（`:527`）。
先发起的旧请求若后到，会在 `Promise.all` 之后把商品、`loadError`、本页 `wallet` ref 与全局
`store.wallet` 一起覆盖回旧值；钱包失败分支还会在旧响应到达时重新点亮 `walletError`
（原 `:397-402` 在两个 then 回调里直接赋值），玩家看到的是已经过期的余额或错误提示。

## 依据

- t504-3 的 RED：`verify_t504_shop_race.test.ts:89 expected 100 to be 60`（该用例文件已不在工作树，按描述重写等价用例）。
- 同类已修模式：verify 页 t504/t511 的请求序号丢弃旧响应、t488 钱包刷新。
- 并行加载守卫 `laiyipao/miniapp/src/test/shop_parallel_load.test.ts` 锁住 `Promise.all`，本次不动并行结构。

## 改动

- `shop.vue:221` 新增 `let loadSeq = 0`。
- `shop.vue:379` `load()` 入口 `const seq = ++loadSeq`；`Promise.all` 之后（`:414`）`if (seq !== loadSeq) return`，过期响应不写任何状态（含 `loading`）。
- `shop.vue:400-412` 钱包 then 回调改为只返回 `{ wallet, ok, error }`，不再直接赋 `walletError`；
  `:428-437` 在序号校验后统一落盘：成功清 `walletError` 并同步 `wallet`/`store.wallet`，失败才写错误。
- 新增 `laiyipao/miniapp/src/subPackages/extra/pages/shop/shop_load_race.test.ts` 两条用例：
  ① 第二次 load 先完成（60），第一次后到（100）时余额条与 `store.wallet` 仍为 60；
  ② 第一次 load 的钱包失败后到时，不得覆盖第二次 load 已清掉的错误提示。

## 验证

- RED（改前源码）：`shop_load_race.test.ts` 2 failed (2)，分别为 `expected '100' to be '60'` 与 `expected true to be false`（`.wallet-error` 又出现）。
- GREEN：`pnpm vitest run src/subPackages/extra/pages/shop` → 7 文件 / 27 用例通过。
- `pnpm type-check`、`pnpm run lint`、`pnpm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）通过。
- 全量 `pnpm test`：330 文件通过 | 1 跳过（331）；2909 用例通过 | 2 跳过（2911）。

## 遗留风险

- `retryWallet`（`:233-239`）直接调 `fetchWallet`，不在 load 序号体系内：若它和并发的 load 交错，
  仍可能出现旧响应覆盖。本次按任务范围只修 load()，未扩大改动。
- 旧响应被丢弃后不会自动重取；页面以最后一次发起的 load 为准（本次范围内没有发现需要额外刷新）。
