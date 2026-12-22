# 2026-12-19 045 · 战斗页逐交互可用性审计与最小修复（t498）

## 目标
战斗页（`laiyipao/miniapp/src/pages/battle`）不看「能开」，逐交互闭环审计：暂停/继续、放弃/撤退、速度、选卡、结算、战报跳转、音效、错误空态、超时重试、按钮 loading/重复点击。只修「有实证 + 可最小独立验证」的问题；不改战斗数值/判定；不能确证的写入清单不猜改。

## 逐交互审计结论（file:line 证据）

| 交互 | 入口 | 调后端/引擎 | 返回使用 | 失败反馈 | 守卫/重复点击 | 结论 |
|---|---|---|---|---|---|---|
| 暂停/继续 | `doPause`/`doResume` battle.vue:1933/1945 | 引擎 pause/resume | 是 | — | 状态守卫 | 完整 |
| 放弃/撤退 | `abandon` battle.vue:1788-1833 | `api.abandonBattle` | refunded_energy toast | catch toast | `abandoning`+`!tokenId` | **发现缺口**（下） |
| 倍速 | `setSpeed` battle.vue:967-981 | 引擎 setSpeed | 是 | — | 档位守卫 | 完整 |
| 选卡 | `takeCard`/`discardCard`/`skipCards` battle.vue:2319/2433/2450 | 引擎 | replay_hash | — | `phase!=='card_select'` 幂等 | 完整 |
| 结算 | `settle` battle.vue:1613-1696 | `api.settleBattle` | 兜底战报 | settleFailed 兜底 | `settled` 守卫+404 一次重试 | 完整 |
| 战报跳转 | `goBattleReport` battle.vue:1742 | 导航 | battle_id 校验 | — | `battle_id>0` | 完整 |
| 音效开关 | `toggleMute` battle.vue:1903 | sfx unlock | 确认音 | — | 幂等 | 完整 |
| 错误空态 | startError/settleFailed | — | — | 有提示 | — | 完整 |
| canvas 停/倍速 | `pause/resume/isPaused/setSpeed` canvas.ts:2758-2825 | 双时钟停 | 暂停时 setSpeed 只记档位 | — | — | 非缺陷 |
| 分享卡 | ShareChallengeCard.vue `generate`:56-75 `copy`:78-85 | api | code 展示 | ApiError 提示 | `busy`+`code` 守卫 | 完整 |
| sfx 解锁 | `unlockSfx` sfx.ts:115-118 | — | — | — | `if(unlocked)return` 幂等 | 非缺陷 |

## 唯一确证缺口：放弃成功后结算面板残留 → 二次放弃

**证据链**：
- `settleResult` 仅在 `settle()` battle.vue:1649/1683 赋值；`abandon()` 成功分支（1788-1833，原）只 `clearTokenSnapshot()`，未清 `settleResult`。
- 结算失败→放弃路径下：`settleResult.error` 存在 → 结算面板 `v-if="settleResult"`（388 行）、放弃入口 162 行 `v-if="!settled || (settleResult&&settleResult.error)"`、453 行 `v-if="settleResult.error"` 全部残留。
- `abandon()` 成功仅置 `settled=true` 并 800ms 后 `navigateBack()`；窗口内二次点击放弃 → 第二次 `abandonBattle`（token 已 used）→ 服务端 409 → 误导性错误 toast；语义上「已放弃」却仍显示「战绩未入账」兜底战报。

**最小修复**：`abandon()` 成功分支加 `settleResult.value = null`（与 `stopLoop()`/`clearTokenSnapshot()` 同处）。不改任何战斗数值/判定。

## RED → GREEN → 注入反证

测试：`battle.test.ts` 新增用例「放弃成功后立即收起结算兜底面板：800ms 跳转窗口内不得二次放弃（t498 可用性审计）」（置于「结算失败后仍可放弃退体力」之后）。模拟结算失败兜底卡 → 点放弃 → 断言放弃后 `wrapper.text()` 不含「服务器忙」且无「放弃并退回体力」按钮。

- **RED**（未改生产代码）：`1 failed | 66 skipped`，`AssertionError: 放弃后不该再显示「服务器忙」兜底战报: expected '防线800 / 1000第 undefined 关 · undefined…' not to contain '服务器忙'`；Received 串含 `战绩未入账…服务器忙放弃并退回体力本地回放哈希 fallbackhash`；`RED_EXIT=1`。
- **GREEN**（加 `settleResult.value = null`）：`1 passed | 66 skipped`；`GREEN_EXIT=0`。
- **注入反证**（临时移除该行）：`1 failed | 66 skipped`，同一 AssertionError；`COUNTER_EXIT=1`。随后恢复修复。

## 门禁（全部 EXIT=0）

| 命令 | 结果 |
|---|---|
| `npm run type-check` | `TYPECHECK_EXIT=0` |
| `npm run type-check:test` | `TYPECHECK_TEST_EXIT=0` |
| `npx vitest run src/pages/battle/battle.test.ts` | 67 passed (67)，`BATTLE_EXIT=0` |
| `npm test`（全量） | 300 passed \| 1 skipped files；2660 passed \| 2 skipped tests；`FULLTEST_EXIT=0` |
| `node scripts/check-docs-integrity.mjs` | 失效 0；.tmp-* 0；规模指标 5 项；`DOCS_EXIT=0` |

## 改动文件
- `laiyipao/miniapp/src/pages/battle/battle.vue`：abandon 成功分支加 `settleResult.value = null`（+ 注释）。
- `laiyipao/miniapp/src/pages/battle/battle.test.ts`：新增 1 条可证伪用例。

## 未确证项（不猜改）
- 导航类按钮（retryLevel/goNextLevel/goEndgame/backToStage）无 loading 守卫，但 `uni.redirectTo` 同步、重复调用第二次失败无害，非可用性缺口。
- 结算仅对 404 not_found 重试一次，其它网络错误直接兜底卡（有提示+可重试入口），符合「失败有反馈」，不改。
- 未做真机/浏览器人工走查，以上为静态取证 + 组件测试闭环。
