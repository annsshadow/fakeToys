# 2026-12-19 048 · Retry-After 响应头接入 ApiError 与 429 倒计时（t508）

## 目标与来源
来源 t504 note 047 未确证项：客户端 `ApiError` 不带 Retry-After 响应头，429 倒计时只能用服务端默认 60s。本任务把 Retry-After 头（秒数 / HTTP-date 两形态）作为可选字段带到错误对象，`battle.vue` 的 429 倒计时优先用它、缺失回退 60s（t504 行为不变）。范围 `laiyipao/miniapp/src/api/client.ts`、`laiyipao/miniapp/src/pages/battle/battle.vue`。不改战斗数值/判定，不改变现有错误码/文案判定。

## 契约取证（先读后改）
- `server/internal/httpapi/httperr/codes.go:58-59,107-109`（note 047 已取证）：`CodeRateLimited="rate_limited"` → HTTP 429，`Render` 自动写 `Retry-After: 60` 头。
- `client.ts:229-238`（改前）：`ApiError{status, code, message}` 三字段，未读响应头。
- `client.ts:449-510`：`request` 的非 2xx 分支 `success(res)` 中 `res.header` 可用（同文件 `fetchConfigIfVersion:794` 已有 `res.header` 读取先例）；401 刷新重试分支 `r2` 同理。
- `client.ts:824-836` `headerTimeMs`：已有「键大小写两路试」惯例（uni-app H5/小程序 header 键处理不一致），本任务沿用。
- `battle.vue:645-670`：t504 的 `RETRY_AFTER_DEFAULT_SEC=60` + 倒计时状态机，429 分支固定 `startRateLimitCountdown(RETRY_AFTER_DEFAULT_SEC)`。

## 实现
### client.ts
1. `ApiError` 增加第 4 个可选参数 `readonly retryAfterSec?: number`，前 3 参（status/code/message）与既有 `new ApiError(...)` 调用全部保持原样，错误码/文案判定不变。
2. 新增纯函数 `parseRetryAfter(headers, nowMs = Date.now())`：
   - 键 `Retry-After` / `retry-after` 两路都试；值非字符串 / 空串 → undefined。
   - **delay-seconds**：`^\d+(\.\d+)?$` → `Math.max(0, Math.ceil(n))`（非有限 → undefined）。
   - **HTTP-date**：`Date.parse` 有限 → `Math.max(0, Math.ceil((t - nowMs) / 1000))`；不可解析 → undefined。
   - 缺失 / 非法一律 undefined，不在 api 层硬编码策略，交由 battle 层回退。
3. `request` 主分支（429 走这里，status 非 401）构造 ApiError 时传入 `parseRetryAfter(res.header ?? {})`。401 刷新重试分支不传（该分支的失败码是 401/4xx，429 不会从它产出；保持最小改动）。

### battle.vue
1. 新增 `retryAfterSecondsOf(e)`：取 `e.retryAfterSec`，仅当 `number && finite && > 0` 才采用，否则回退 `RETRY_AFTER_DEFAULT_SEC=60`。
2. `settle()` catch 中 `if (limited) startRateLimitCountdown(retryAfterSecondsOf(e))`，替换原固定 60s。倒计时状态机 / 按钮 disabled / 卸载清理（t504）均不动。
3. `settleErrorHint` 文案模板不变（仍按 `rateLimitRemaining` 实时显示 N 秒），只因 N 来源改为服务端值而自然显示 15s/60s。

## RED → GREEN → 注入反证（还原 SHA 一致）
新增 6 条可证伪测试：
- **client.test.ts**（`429 Retry-After 响应头` describe，4 条）：① 数字秒 `Retry-After: 15` → `retryAfterSec=15` 且 status/code/message 判定不变；② 小写键 `retry-after: 7` → 7；③ HTTP-date（now+25s）→ 折算 24~25s；④ 缺失 / 非法 `garbage` → undefined。helper `queueResponses` 扩展支持 `header` 透传。
  - **RED**：3 failed | 1 passed（`expected undefined to be 7` / HTTP-date `received undefined`；缺失场景本就 undefined 故绿）；`CLIENT_RED_EXIT=1`。
  - **GREEN**：81 passed；`CLIENT_GREEN_EXIT=0`。
- **battle.test.ts**（t508 段，2 条）：① 429 + `retryAfterSec=15` → 文案含「15 秒后重试」、不含「60 秒后重试」、按钮倒计时期间 disabled、推进 15s 后解禁、全程仅 1 次结算；② 429 无 `retryAfterSec` → 回退「60 秒后重试」（t504 行为不变）。
  - **RED**（battle.vue 未改，固定 60s）：1 failed | 1 passed（失败点：`应显示服务端 Retry-After 的 15 秒` 断言，实收「请 60 秒后重试」）；`BATTLE_RED_EXIT=1`。
  - **GREEN**：2 passed；`BATTLE_GREEN_EXIT=0`。
  - **注入反证**：临时把 `retryAfterSecondsOf` 的 `sec` 改为常量 0（模拟忽略服务端头）→ 1 failed，`COUNTERPROOF_EXIT=1`；按原样还原后 SHA256 与基线逐字一致：
    - `client.ts = F6F951B3D461DB74BC98D5FCDC8270F14A90ED32E5692FF414F828592D4F4F78`
    - `client.test.ts = BFD1C0922CFFD59FFAF11F96E9AE9ECA0D9573AB39A186D6BBB93AC4B9C95356`
    - `battle.vue = 1B5C482944B268824CC9B140004A6662BF23899B4B6BF0E3712C44C02928D167`
    - `battle.test.ts = C56BCBC5FBF905E46997FEBBA426FBFF22A879B3636A40EBC8DE1031A3C636EC`

## 门禁（全部 EXIT=0）
| 命令 | 结果 |
|---|---|
| `npm run type-check` | `TYPECHECK_EXIT=0` |
| `npm run type-check:test` | `TYPECHECK_TEST_EXIT=0` |
| `npx vitest run src/api/client.test.ts src/pages/battle/battle.test.ts`（定向） | 2 files / 156 passed；`TARGETED_EXIT=0` |
| `npm test`（全量） | 300 passed \| 1 skipped files；2672 passed \| 2 skipped tests；`FULLTEST_EXIT=0` |
| `node scripts/check-docs-integrity.mjs` | 失效 0；.tmp-* 0；规模指标 5 项；`DOCS_EXIT=0` |

## 改动文件
- `laiyipao/miniapp/src/api/client.ts`：`ApiError.retryAfterSec` 可选字段 + `parseRetryAfter` 纯函数 + request 非 2xx 分支携带头。
- `laiyipao/miniapp/src/api/client.test.ts`：helper 支持 header；新增 4 条 Retry-After 测试。
- `laiyipao/miniapp/src/pages/battle/battle.vue`：`retryAfterSecondsOf` + 429 倒计时改用服务端值。
- `laiyipao/miniapp/src/pages/battle/battle.test.ts`：新增 2 条 t508 测试。

## 未确证项（不猜改）
- 429 错误若来自 401 刷新重试分支（`r2`），该分支构造 ApiError 未传 Retry-After；但服务端 429 不会由 401 重试产出（401 刷新成功后的重试拿 4xx/2xx，拿 429 概率极低且需服务端在刷新后仍限流），故本任务未覆盖，保持最小改动。若未来要求全路径一致，可在该分支补 `parseRetryAfter(r2.header ?? {})`。
- HTTP-date 折算依赖客户端本地时钟（`Date.now()`），未与服务器时钟校准；与 `headerTimeMs` 同样口径。时钟偏差大时秒数会偏，但为保守方向（早到则多等、晚到则少等），不提前放行。
- `Retry-After` 为 0 / 负数 / 小数：本实现 `Math.ceil` 后至少 1 秒（`startRateLimitCountdown` 又 `Math.max(1, ...)`），不会 0 秒放行；未见服务端下发此类值，属防御性兜底。
- 未做真机弱网联调；测试用 fake timers 覆盖倒计时解禁时刻，stderr 的 `build.attacker 缺失` 是 mock 引擎既有告警，与本次改动无关。
