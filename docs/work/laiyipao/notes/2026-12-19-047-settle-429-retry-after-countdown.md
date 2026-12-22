# 2026-12-19 047 · 结算 429：接入 Retry-After 倒计时并禁用重试（t504）

## 目标与来源
来源 t500 note 046 未确证项：429 的 Retry-After 未接入。范围 `laiyipao/miniapp/src/pages/battle`。要求：结算收到 429 时读取 Retry-After（或服务端默认 60s）展示倒计时并禁用重试，倒计时结束才允许重试，不得自动无限重试；其它可重试错误沿用 t500 一次退避不叠加。

## 服务端契约取证（先读后改）
- `server/internal/httpapi/httperr/codes.go:58-59,107-109`：`CodeRateLimited="rate_limited"` → HTTP 429，限流窗口 = limiter.Expiration（1 分钟），Retry-After 取 60；契约表 `errorContracts` 由 `Render` 自动写 Retry-After 头，`error_entry_test.go` 用 AST 扫描全仓 `httperr.New(...)` 断言码/状态一致。
- 客户端 `miniapp/src/api/client.ts:229-238`：`ApiError{status, code, message}` —— **不带 Retry-After 响应头**（`request` 只从 `data.error` 取 code/message，未读 `res.header['Retry-After']`）。故本任务按契约允许用服务端默认 60s，不改动 api 层。
- 现状：`battle.vue isRetryableSettleError` 对 429 返回 false（只认 status 0 或 5xx）→ 429 直接落兜底、`retryable:false`、无倒计时、无重试入口。

## 判据与实现（battle.vue）
1. `isRateLimited(e)`：`status===429 || code==='rate_limited'`。
2. `RETRY_AFTER_DEFAULT_SEC=60` + `rateLimitRemaining ref` + `startRateLimitCountdown/stopRateLimitCountdown`（1s tick 递减，归零自停）。
3. `settle()` 外层 catch：`const limited = isRateLimited(e)`；429 启动倒计时（不进 t500 的 20ms 退避——`isRetryableSettleError(429)=false` 已在首报 catch 走 `throw e` 到这里，自动重试次数仍为 0）；兜底 `settleResult` 置 `retryable: isRetryableSettleError(e) || limited`、`rateLimited: limited`。
4. `settleErrorHint` 对 `rateLimited` 给专门文案「请求过于频繁…请 N 秒后重试。倒计时结束前不能重试。」，不伪装成瞬时错误。
5. 模板重试按钮：`v-if="settleResult.retryable"`，`:class="{ disabled: rateLimitRemaining > 0 }"`，文案 `重试上报（Ns）`/`重试上报`（归零）。
6. `retrySettle()` 行为守卫：`rateLimitRemaining > 0` 直接 return（按钮 disabled 之外的双保险），重试前 `stopRateLimitCountdown()`。
7. `onUnload` 清倒计时定时器，避免已卸载页面无效 tick。

## RED → GREEN → 注入反证（还原 SHA 一致）
新增 2 条可证伪测试（battle.test.ts，插在 t500 导航单飞测试后）：
- ①「429 不自动重试（仅 1 次请求）+ 倒计时文案 + 重试按钮禁用」：断言 settleBattle 仅 1 次、startBattle 仅 1 次、文案含「秒后重试」、重试按钮含 `disabled`、倒计时期间点击不重报。
- ②「倒计时结束后重试按钮解禁，手动点击才重报」：`vi.advanceTimersByTimeAsync(60_000)` 后按钮不含 `disabled`，点击才重报且成功展示真实结算（不伪造）。
- **RED**（旧实现）：`2 failed | 71 skipped`；失败点 `expected undefined to be truthy`（无重试入口）+ `429 应展示 Retry-After 倒计时文案` 断言失败；`RED_EXIT=1`。
- **GREEN**：`2 passed | 71 skipped`；`GREEN_EXIT=0`。
- **注入反证**：临时将 `isRateLimited` 改为恒 `return false` → `2 failed`（`COUNTER_EXIT=1`）；按原样还原后 SHA256 与基线逐字一致：
  - `battle.vue = 6E32F01BDDE82C3B77106E61B96D195CD8A7ADFF6846036A4F5D5C8307D1A089`
  - `battle.test.ts = 5FD741561440F8C4EEB21F4E2779D3873B9D3C0736C09A4F9747FA10ED4DE93E`

## 门禁（全部 EXIT=0）
| 命令 | 结果 |
|---|---|
| `npm run type-check` | `TYPECHECK_EXIT=0` |
| `npm run type-check:test` | `TYPECHECK_TEST_EXIT=0` |
| `npx vitest run src/pages/battle/battle.test.ts -t t504` | 2 passed（RED 时 2 failed）；`GREEN_EXIT=0` |
| `npm test`（全量） | 300 passed \| 1 skipped files；2666 passed \| 2 skipped tests；`FULLTEST_EXIT=0` |
| `node scripts/check-docs-integrity.mjs` | 失效 0；.tmp-* 0；规模指标 5 项；`DOCS_EXIT=0` |

## 改动文件
- `laiyipao/miniapp/src/pages/battle/battle.vue`：429 识别、Retry-After 倒计时状态机、兜底标记、重试按钮约束、卸载清理。
- `laiyipao/miniapp/src/pages/battle/battle.test.ts`：新增 2 条可证伪测试。

## 未确证项（不猜改）
- 客户端 `ApiError` 未携带 Retry-After 响应头，本任务用服务端默认 60s；若要按服务端实际下发值动态倒计时，需改 api 层 `request` 读取 `res.header['Retry-After']` 并挂到 ApiError（超出本任务 battle 范围，未做）。
- 倒计时用客户端本地 1s tick（fake timers 可测），未与服务器时钟校准；真机切后台时 setInterval 可能被节流，解禁时刻可能略晚于 60s（保守方向，不会提前放行）。
- 429 之后若玩家放弃退体力，倒计时继续在后台走完但无副作用（onUnload 已清）。
