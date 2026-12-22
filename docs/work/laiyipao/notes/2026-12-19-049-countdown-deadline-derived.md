# 2026-12-19 049 · 429 倒计时改截止时间派生，修复后台节流剩余偏多（t511）

## 目标与来源
来源 t508 note 048 未确证项「真机后台计时节流」。问题：429 倒计时用 1s tick 递减 `rateLimitRemaining`；小程序 onHide 后 setInterval 被节流/暂停，回前台时剩余秒数停在离开时的值（偏多），重试按钮被多锁一段时间。要求：改为截止时间戳（expiresAt）派生剩余秒数，tick 只做重算显示、onShow 立即重算；后台回来不偏多，前台正常使用行为不变。不动 429 判定、按钮约束、t504/t508 文案。范围 `laiyipao/miniapp/src/pages/battle/battle.vue` 与 `battle.test.ts`。

## 取证（先读后改）
- `battle.vue:650-666`（改前）：`RETRY_AFTER_DEFAULT_SEC=60`、`rateLimitRemaining=ref(0)`、`rateLimitTimer`；`startRateLimitCountdown(seconds)` 设 `rateLimitRemaining=Math.max(1,floor(seconds))` 后 `setInterval(() => rateLimitRemaining-1,1000)` —— **纯递减，无截止时间**。
- `battle.vue:2083-2093` `onHide`：只 `doPause('hide')`，**不碰倒计时定时器**。
- `battle.vue:2095-2104` `onShow`（改前）：只做暂停对账（`!paused && renderer.isPaused() → paused=true`），**不重算倒计时**。
- `battle.vue:1798` `retrySettle`：`rateLimitRemaining.value>0` 守卫；`battle.vue:1988` `onUnload`：`stopRateLimitCountdown()`。
- 结论：确凿缺口 —— 后台节流期间定时器不跑，剩余值冻结在离开时；onShow 无重算，回来偏多。

## 实现（battle.vue，最小改动）
1. 新增 `let rateLimitExpiresAt = 0`（截止时间戳 ms，0=无倒计时）。
2. 新增 `recalcRateLimitRemaining()`：`rateLimitRemaining.value = Math.max(0, Math.ceil((rateLimitExpiresAt - Date.now())/1000))`；归零调 `stopRateLimitCountdown()`。**这是唯一剩余值来源**，tick 与 onShow 共用。
3. `stopRateLimitCountdown()`：清定时器后置 `rateLimitExpiresAt = 0`。
4. `startRateLimitCountdown(seconds)`：`stop` → `rateLimitExpiresAt = Date.now() + Math.max(1,floor(seconds))*1000` → 立即 `recalc` → 若 expiresAt 仍非 0 则 `setInterval(recalcRateLimitRemaining,1000)`。
5. `onShow` 回调**最前面**加 `recalcRateLimitRemaining()`（expiresAt=0 时直接返回，无副作用；暂停对账逻辑原样不动）。

行为不变论证：`ceil((now+sec*1000 - now)/1000)=sec`，起始值与旧 `floor(sec)` 一致（sec 为整数）；前台 tick 随墙钟推进重算，t504/t508 的 `advanceTimersByTimeAsync(60_000/15_000)` 会同步推进 fake Date，重算到 0 解禁。`Math.ceil` 保证未满 1s 时至少显示 1，不会提前放行。429 判定（`isRateLimited`）、按钮约束（`rateLimitRemaining>0`）、Retry-After 文案模板均未改。

## RED → GREEN → 注入反证（还原 SHA 一致）
新增 2 条可证伪测试（battle.test.ts，插在 t508 段后），用 `vi.setSystemTime()` 推进墙钟但不触发定时器，精确模拟「后台节流定时器不跑、墙钟照走」，再 `triggerUniHook(vm,'onShow')`：
- ①「后台节流后 onShow 按墙钟重算」：429 + retryAfterSec=15 → 起始 15 秒；墙钟 +5s、定时器不触发、onShow → 应显示 10 秒。
- ②「后台超过窗口回前台立即解禁」：429 + 15s → 起始按钮 disabled；墙钟 +20s、onShow → 按钮应解禁。
- 测试设施补强：`FakeRenderer` 补 `isPaused()`（真实渲染器有此方法，onShow 对账用；替身缺导致初次 RED 抛 `renderer.value?.isPaused is not a function`，非倒计时断言失败，补齐后 RED 才落在真实断言上）。
- **RED**（旧递减实现）：`2 failed | 75 skipped`，`RED_EXIT=1`；失败点 ①「expected '…请 15 秒后重试…' to contain '10 秒后重试'」、②「expected ['btn','disabled'] to not include 'disabled'」——正是倒计时断言本身。
- **GREEN**：`2 passed`（连同 t504/t508 共 6 条 429 测试全过）；`GREEN_EXIT=0`。
- **注入反证**：临时移除 onShow 里的 `recalcRateLimitRemaining()` → t511 两条全红，`COUNTER_EXIT=1`；按原还原后 SHA256 与 GREEN 基线逐字一致：
  - `battle.vue = 1B9ED1C42A5ABA5D900BACB50953C6CE5C3267B6DF3DB90A73CB201F9545B86D`
  - `battle.test.ts = 6B6E44F1785F0948D1F862F6C038D44C71BEA8663DF26186A43070A32B4D0356`

## 门禁（全部 EXIT=0）
| 命令 | 结果 |
|---|---|
| `npm run type-check` | `TYPECHECK_EXIT=0` |
| `npm run type-check:test` | `TYPECHECK_TEST_EXIT=0` |
| `npx vitest run src/pages/battle/battle.test.ts`（定向） | 77 passed；`TARGETED_EXIT=0` |
| `npm test`（全量） | 300 passed \| 1 skipped files；2674 passed \| 2 skipped tests；`FULLTEST_EXIT=0` |
| `node scripts/check-docs-integrity.mjs` | 失效 0；.tmp-* 0；规模指标 5 项；`DOCS_EXIT=0` |

全量 2674 比 t508 的 2672 多 2 条，正是本次新增的 2 条 t511 测试。

## 改动文件
- `laiyipao/miniapp/src/pages/battle/battle.vue`：expiresAt 派生状态机 + onShow 重算。
- `laiyipao/miniapp/src/pages/battle/battle.test.ts`：新增 2 条 t511 测试 + FakeRenderer 补 `isPaused()`。

## 未确证项（不猜改）
- 用 fake timers 的 `setSystemTime()` 模拟后台墙钟跳跃，未做真机 onHide/onShow 联调；真机 setInterval 节流程度因平台而异，但 expiresAt 派生只依赖 Date.now()，与定时器是否触发解耦，方向正确。
- 倒计时依赖客户端本地时钟（Date.now()），未与服务器时钟校准（与 t508 HTTP-date 折算同口径）；429 窗口本身是服务端下发的相对秒数，起点取本地 Date.now()，偏差为本地时钟快慢，量级远小于原「定时器冻结整段后台」的偏多。
- `onHide` 未停定时器（保持原样）：后台定时器仍会跑，只是被平台节流；onShow 重算会把已流逝部分扣掉，不影响正确性。是否额外在 onHide 停定时器属优化，未做（超出最小修复范围）。
