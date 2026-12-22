# 2026-12-19 046 · 战斗结算失败恢复：非 404 可重试错误退避重试 + 导航 loading 守卫（t500）

## 目标与来源
来源 t498 note 045 未确证项。范围 `laiyipao/miniapp/src/pages/battle`。三件事：①结算对 5xx/网络错误补一次退避重试 + 明确文案 + 重试入口（不伪造成功）；②导航按钮单飞守卫；③确认失败重试不重复扣体力/结算（服务端幂等权威）。不改战斗数值/判定。

## 服务端契约取证（先读后改）
- 错误码表 `server/internal/httpapi/httperr/codes.go:25-119`：可重试=500 `internal_error`、503 `service_unavailable`(Retry-After 5)/`db_unavailable`(5)/`export_busy`(3)；429 `rate_limited`(Retry-After **60**)；不可重试=400 `bad_json`/`bad_input`、401、403、404 `not_found`、409 `idempotency_conflict`、413、422 `settle_rejected`。`contract_r96_test.go` 逐类锚死。
- 客户端 `miniapp/src/api/client.ts:229-238` `ApiError{status,code,message}`；网络错误 `status=0, code='network_error'`（client.ts:511）；`settleBattle`= `request('/battle/settle',{method:'POST',body:payload})`（client.ts:1100）。
- 幂等权威 `server/internal/service/game.go:248-250,492`：`SettleBattle` 靠 `battle_tokens.used_at` 条件 UPDATE 抢占，同 token 重复结算→ErrTokenUsed→422。**关键**：首次请求若已落账仅响应丢失，重报会撞 422 → 必须如实落兜底，不得伪造成成功。

## 判据与实现（battle.vue）
1. `isRetryableSettleError(e)`：`status===0`（网络/超时）或 5xx（500-599）→ 可重试；404（走重取 token）/422/409/400/401/403/413/**429**（60s 退避超出"一次短退避"范围，如实提示）→ 不可重试。
2. `settle()` 首报行保留 `res = await api.settleBattle(payload)`（兼容 `battle_settle_battleid_contract.test.ts` 的文本锚点）。catch 分三路：可重试→`SETTLE_RETRY_DELAY_MS=20` 退避后用**同一 payload/token** 重报；404→重取一次凭证重报；其余→抛出落兜底。
3. 兜底 `settleResult` 新增 `retryable` 标志；`settleErrorHint` 对可重试错误给专门文案；模板失败卡新增「重试上报」按钮（仅 `retryable` 可见）。`retrySettle()` 复用同一引擎/token（类型用 `as BattleEngine|null` 还原，沿用 fallbackTick 惯例），放开 `settled` 单飞后重走 settle——不重新申请凭证→不重复扣体力。
4. 导航单飞：`navBusy` ref + `guardedNav()`（600ms 窗口），包住 `backToStage`/`goEndgame`/`goBattleReport`/`retryLevel`/`goNextLevel` 五个跳转，防连点重复跳转/双请求。

## RED → GREEN → 注入反证（还原 SHA 一致）
新增 4 条可证伪测试（`battle.test.ts`，插在 R151 非404测试后）：503 退避重报成功、网络错误(status 0)退避重报、退避仍失败落 retryable 兜底+重试入口、导航单飞。
- **RED**（旧实现）：`4 failed | 67 skipped`，`AssertionError: expected "vi.fn()" to be called 2 times, but got 1 times`（无退避重报）+ `成功结算应有战报入口: expected undefined to be truthy`（旧实现无 battle_id 消费路径差异）；`RED_EXIT=1`。
- **GREEN**：`4 passed | 67 skipped`；`GREEN2_EXIT=0`。
- **注入反证**：临时将 `isRetryableSettleError` 改为恒 `return false` → `4 failed`（`COUNTER_EXIT=1`）；按原样还原后 `battle.vue` SHA256 与基线逐字一致：
  - 基线/还原 `battle.vue = 7429511BCD3D807B41413A2728E03AEFCEE9C667D782ABE5FD14D8B322B263FA`
  - `battle.test.ts = D59C7F066753761FD947F3580A3A2ADDF43B009C049EE5D66010872C7621ABE0`

## 门禁（全部 EXIT=0）
| 命令 | 结果 |
|---|---|
| `npm run type-check` | `TYPECHECK_EXIT=0` |
| `npm run type-check:test` | `TYPECHECK_TEST_EXIT=0` |
| `npx vitest run src/pages/battle/battle.test.ts src/test/battle_settle_battleid_contract.test.ts` | 72 passed (72)，`TARGET_EXIT=0` |
| `npm test`（全量） | 300 passed \| 1 skipped files；2664 passed \| 2 skipped tests；`FULLTEST_EXIT=0` |
| `node scripts/check-docs-integrity.mjs` | 失效 0；.tmp-* 0；规模指标 5 项；`DOCS_EXIT=0` |

## 改动文件
- `laiyipao/miniapp/src/pages/battle/battle.vue`：可重试判据、退避重报、retryable 兜底、重试上报按钮/函数、导航单飞守卫。
- `laiyipao/miniapp/src/pages/battle/battle.test.ts`：新增 4 条可证伪测试。

## 未确证项（不猜改）
- 429 rate_limited 的 60s 退避未做自动重试（超出"一次短退避"目标），仅如实提示；若后续要覆盖需专门的长退避/定时重试设计。
- 首次落账但响应丢失 → 重报撞 422 的情形，按服务端幂等权威落兜底（不伪造成功），玩家可放弃退体力或重开——这是有意的保守口径，不是缺陷。
- 未做真机弱网走查；退避 20ms 为前端常量，服务端 503 的 Retry-After(5s) 未接入（前端 ApiError 未携带该头）。
