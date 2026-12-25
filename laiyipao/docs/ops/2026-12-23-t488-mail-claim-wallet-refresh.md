# t488：邮件领取后客户端钱包未刷新（t482-1）

## 1. 问题

邮件领取成功后，服务端已按 `reward_json` 原子入账 `coin/gem/energy/keys`，但客户端只把 `item.claimed` 置为 `true`，未同步 `store.wallet`。玩家在结算页领取含「体力」的邮件后返回「再来一局」，`battle.vue` 的体力门禁仍读旧 `store.wallet.energy`，会误报「体力不足」或放行后被服务端拒绝。

## 2. 依据

- `laiyipao/miniapp/src/subPackages/extra/pages/mail/mail.vue:44-61`（改前）：`claim()` 在 `await api.claimMail(id)` 后只执行 `item.claimed = true` 与埋点，无钱包刷新。
- `laiyipao/server/internal/service/mail.go:58-63,159-207`：`ClaimMail` 按 `isWalletKey`（`coin/gem/energy/keys` 及 token 白名单）原子入账。
- `laiyipao/miniapp/src/pages/battle/battle.vue:2466`：`retryLevel()` 用 `store.wallet.energy` 预检体力；同族 `signin.vue:521/550/565`、`shop.vue:422`、`bag.vue:926` 均在写后同步钱包。
- `laiyipao/miniapp/src/store/game.ts:567-578`：`refreshWallet()` 调 `api.fetchWallet()` 并更新 `wallet.value`，内部吞掉刷新错误，不阻断领取结果。

## 3. 改动

- `laiyipao/miniapp/src/subPackages/extra/pages/mail/mail.vue`：引入 `useGameStore`，在 `item.claimed = true` 后加 `await store.refreshWallet()`（含注释说明原因）。
- `laiyipao/miniapp/src/subPackages/extra/pages/mail/mail_claim_guard.test.ts`：`vi.mock('@/api/client')` 补 `fetchWallet`，`beforeEach` 设定默认钱包；新增 `describe('邮件领取后的钱包同步')` 两条用例：resolve 后 `fetchWallet` 恰调用 1 次且 `store.wallet.energy` 同步服务端入账值；reject 时不调用 `fetchWallet` 且按钮保持可重试、错误提示可见。

## 4. 验证

- RED（改前）：`pnpm exec vitest run src/subPackages/extra/pages/mail/mail_claim_guard.test.ts --reporter=verbose` → **1 failed | 4 passed (5)**；`AssertionError: expected "vi.fn()" to be called 1 times, but got 0 times`（:185）。
- GREEN（改后）：同命令 **5 passed (5)**。
- 门禁：`pnpm run lint`、`pnpm run type-check`、`pnpm run type-check:test`、`pnpm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）、`pnpm run build:h5` 与 `pnpm run size:check`（1053 KB / 预算 1080 KB）通过。
- 全量：`pnpm test` → **324 文件通过 | 1 跳过（325）；2897 用例通过 | 2 跳过（2899）**（含并行成员在 `verify.vue` 的 1 条新增用例，本任务未触碰该文件）。

## 5. 遗留风险

- `refreshWallet()` 内部吞掉 `/wallet` 刷新失败：领取本身已成功，极端弱网下钱包余额可能短暂滞后，返回结算页仍可能误判；这是 store 既有兜底契约，未在本次最小改动内扩大范围。
- 未做真机浏览器走查；本轮验证为行为级单测 + 静态门禁 + H5 构建。
