# 2026-12-19 050 · 429 倒计时 timer 随 onHide/onShow 暂停/重启（不叠加）（t513）

## 目标与来源
来源 t511 note 049 未确证项「未 onHide 停定时器」。现状：onHide 只暂停引擎，429 倒计时 setInterval 继续存在（后台节流下虽不跑但可能累积/恢复时触发）。要求：onHide 清定时器（保留 expiresAt），onShow 先 recalc 再在仍有剩余且页面可见时重启 tick（不叠加）；无倒计时无副作用；不动 429 判定/按钮约束/文案。范围 `laiyipao/miniapp/src/pages/battle/battle.vue` 与 `battle.test.ts`。

## 取证（先读后改）
- `battle.vue:655-676`（改前）：`rateLimitTimer`（setInterval）、`rateLimitExpiresAt`（截止戳 ms，0=无）、`recalcRateLimitRemaining()`（唯一剩余值来源 `ceil((expiresAt-Date.now())/1000)`，归零调 stop）、`stopRateLimitCountdown()`（清 timer + 清 expiresAt）、`startRateLimitCountdown(seconds)`（stop→设 expiresAt→recalc→若 expiresAt 非0 则 setInterval）。
- `onHide(2093-2103)`（改前）：只 `doPause('hide')`（`doPause:2073-2083` 停引擎 renderer + 停降级循环 timerId），**完全不碰 rateLimitTimer**。
- `onShow(2105-2118)`（改前）：t511 加的 `recalcRateLimitRemaining()` 按墙钟重算剩余（正确），但**不重启 timer**。
- 生命周期缺口确凿：429 失败启动的 rateLimitTimer 从建立到 onUnload 一直存在；后台期间既不停也不重启，t511 只修了「剩余值按墙钟派生正确」，没管 timer 生命周期。

## 实现（battle.vue，最小改动，两处）
1. `onHide` 回调**最前面**（早退判断 `if (settled||startError) return` 之前）加：`if (rateLimitTimer) { clearInterval(rateLimitTimer); rateLimitTimer = null }` —— 只清 timer、**保留 expiresAt**（墙钟剩余不重置）；放早退之前确保已结算/出错态也不残留定时器。
2. `onShow` 的 `recalcRateLimitRemaining()` 之后加：`if (rateLimitExpiresAt && !rateLimitTimer) rateLimitTimer = setInterval(recalcRateLimitRemaining, 1000)` —— 回前台若仍有倒计时且 tick 未运行则重启一个，`!rateLimitTimer` 保证不叠加；归零时 recalc 已调 stopRateLimitCountdown 清掉 expiresAt，此处不会误启（窗口过后不重启）。

行为不变论证：429 判定（`isRateLimited`/`retryAfterSecondsOf`）、按钮约束（`rateLimitRemaining>0`）、t504/t508 文案模板均未改；onHide 清 timer 后剩余值冻结在 expiresAt（墙钟仍在走），onShow recalc 按墙钟重算（t511 行为）+ 重启 tick，前台正常 hide/show 的剩余秒数与 t511 一致。

## RED → GREEN → 注入反证
新增 2 条可证伪测试（battle.test.ts，插在 t511 段后），用 `vi.getTimerCount()` 观察相对数量（429 启动后多 1 个倒计时 timer；renderer 路径无降级循环 timer，基线稳定）：
- ①「onHide 清倒计时 timer（保留墙钟剩余），onShow 重启」：429+retryAfterSec=15 → 起始「15 秒后重试」、timerCount=withCountdown；onHide → timerCount=withCountdown-1；墙钟+5s + onShow → 「10 秒后重试」、timerCount=withCountdown。
- ②「反复 onHide/onShow 不叠加，窗口过后不再重启」：连续 3 轮 onHide（清）/onShow（重启恰好 1 个），timerCount 恒在 withCountdown-1 / withCountdown 间切换不叠加；墙钟+20s（超窗口）→ onHide/onShow → timerCount=withCountdown-1（不重启）、按钮解禁。
- 测试设施补强：第 2 条末尾 onShow 后需 `await vi.advanceTimersByTimeAsync(0)` 让 Vue 刷新 DOM 再断言按钮（否则旧 DOM 仍显示 disabled）——这是测试设施修正，非放宽断言。
- **RED**（旧实现 onHide 不清 timer）：`2 failed | 77 skipped`，`RED_EXIT=1`；失败点①「onHide 应清掉 429 倒计时 timer（旧实现仍留着）: expected 1 to be 0」②「第 1 轮 onHide 后 timer 应清: expected 1 to be 0」——正是 timer 生命周期断言本身。
- **GREEN**：`2 passed | 77 skipped`，`GREEN_EXIT=0`；定向 `-t 429` 共 8 passed（t504×2+t508×2+t511×2+t513×2），`TARGETED429_EXIT=0`。
- **注入反证**：临时移除 onShow 的重启 if 块 → t513 两条全红「onShow 应重启恰好 1 个 timer: expected 0 to be 1」，`COUNTER_EXIT=1`；注入与还原为精确互逆 edit，还原后重跑 `GREEN_EXIT=0`（2 passed），还原态 SHA256 稳定：
  - `battle.vue = 169208AC29B0D24E29F2259238C101F67A014E735728A7A52AF058ACE0A6C3F2`
  - `battle.test.ts = 5C8F8042AF2ED24D47BD251F35B393A833BAB14632BB7A128885153F77C07F41`

## 门禁（全部 EXIT=0）
| 命令 | 结果 |
|---|---|
| `npm run type-check` | `TYPECHECK_EXIT=0` |
| `npm run type-check:test` | `TYPECHECK_TEST_EXIT=0` |
| `npx vitest run src/pages/battle/battle.test.ts -t 429`（定向） | 8 passed；`TARGETED429_EXIT=0` |
| `npx vitest run src/pages/battle/battle.test.ts`（定向全量） | 79 passed；`BATTLE_FULL_EXIT=0` |
| `npm test`（全量） | 300 passed \| 1 skipped files；2676 passed \| 2 skipped tests；`FULLTEST_EXIT=0` |
| `node scripts/check-docs-integrity.mjs` | 失效 0；.tmp-* 0；规模指标 5 项；`DOCS_EXIT=0` |

全量 2676 比 t511 的 2674 多 2 条，正是本次新增的 2 条 t513 测试。

## 改动文件
- `laiyipao/miniapp/src/pages/battle/battle.vue`：onHide 清 timer（保留 expiresAt，早退前）、onShow recalc 后重启 tick（不叠加）。
- `laiyipao/miniapp/src/pages/battle/battle.test.ts`：新增 2 条 t513 测试（vi.getTimerCount 观察 timer 生命周期）。

## 未确证项（不猜改）
- 用 fake timers 的 `vi.getTimerCount()` 断言 timer 数量，未做真机生命周期联调；实现只依赖「onHide 清 / onShow 重启且 `!rateLimitTimer` 守卫」，与平台定时器节流程度无关，方向正确。
- `onHide` 清 timer 放早退之前，即使 `settled/startError` 也清——此时通常无倒计时（无副作用）；若将来有「结算后仍需倒计时」的场景需重新评估，当前服务端结算失败即置 retryable，不存在该场景。
- 未把 `rateLimitTimer` 纳入全局可见性状态管理（如 pinia），仍是页面闭包变量；onShow 重启依赖页面可见事件本身，未额外判断 `uni.getSystemInfoSync().pageShow` —— 真机 onShow 即页面可见，无需重复判断。
- stderr 的 `build.attacker 缺失` 是 mock 引擎既有告警，与本改动无关。
