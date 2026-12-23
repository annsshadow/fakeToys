# t311：扣费后未开局的体力退款兜底

> 元数据补录（t396，来源：团队任务记录与提交历史）：
> 任务 t311 · attempt 743adcff-9c47-4b19-90f8-a5b5fed6beff · 执行主体 lyp-owner · 日期 2026-12-23 · 状态 completed。
> 独立结果：t318 独立验收 → PASS（lyp-verifier）；其余不可证字段不填。

- 任务：t311（H1，P0）
- 目录：laiyipao/miniapp
- 依据：t310 审计 H1；t313 验收卡（P1-P3 / I1-I5 / S1-S2 / 存储不可用）

## 1. 问题

`startBattle` 成功后服务端已扣体力并发 battle token，但战斗真正开始前有
三条路径直接退出且不退体力：

- 页面卸载：`onUnload` 只置 `pageUnloaded` 并停渲染，setup 续跑后仍会
  调 `startBattle`，成功即 return；
- 引擎/渲染初始化抛错：catch 只设 `startError`；
- 未装备技能：return 前无退款。

另外两点：恢复快照成功时旧代码在开局前就 `clearTokenSnapshot()`，之后
失败会丢 token；快照不区分「已扣费未开局」与「战斗中」。

## 2. 依据

- `laiyipao/server/internal/service/battleabandon.go`：`AbandonBattle` 只对
  未结算 token 有效并退体力、改 token 状态为 abandoned。
- `laiyipao/server/internal/service/game.go`：开局扣体力并写
  `wallet_flows(reason='battle_start', ref_id=tokenID)`。
- t313 验收卡：口径是「`startBattle` resolve 后、任何 return 之前」落快照。

## 3. 改动

`laiyipao/miniapp/src/pages/battle/battle.vue`：

- 快照增 `pending?: boolean`：true = 已扣费未开局可退；缺省/false = 战斗中。
  `saveTokenSnapshot(bt, levelId, pending = false)` 写入该标记。
- 新增 `peekTokenSnapshot()`（只读不清理）与模块级 `refundedTokenIds`
  （:1252）。退款路径不能用 `loadTokenSnapshot()`：它对字段不全的快照是
  清掉并返回 null，等于「快照清了、体力没退」。
- 新增 `refundUnstartedToken(reason)`（:1270）：仅 `pending` 快照退款；
  Set 去重并发卸载；成功 → 清快照 + `store.refreshWallet()`；失败 → 移出
  集合、保留快照供下次重试。
- `startBattle` 成功后立即写 pending 快照（:1897），卸载过则当场退款返回
  （:1899-1901）。
- 未装备技能（:1931）与 catch（:1997）同口径退款。
- 战斗真正开始后才把快照转「战斗中」或清除（:1990-1992）；已卸载则不写回，
  避免复活已退款的 token。
- `onUnload` 置 `pageUnloaded` 后触发退款（:2367-2370）。

`laiyipao/miniapp/src/pages/battle/battle.test.ts`：

- `FakeEngine` 增 `static throwOnConstruct`（构造时抛「引擎初始化失败」，
  用后复位），beforeEach 复位。
- 新增 describe「battle.vue 扣费后未开局退款（t311）」9 个用例：
  P1 扣费后立即卸载（并断言 token 到手前不得退款）、P2 初始化抛错、
  P3 未装备技能、I1 并发重复卸载只退一次、I2 退款后再进页面不复用已退款
  token、I3 退款失败保留快照并可在卸载时重试、I4 retryStart 先退后扣、
  I5 恢复路径不退不扣、存储不可用不阻断开局。

## 4. 验证

- 修复后 `pnpm vitest run src/pages/battle/battle.test.ts`：85/85 通过；
  新增 9 用例 9/9 通过。
- RED：把 `battle.vue` stash 回旧代码再跑新用例：7 failed / 2 passed
  （I5 与存储不可用按设计在旧代码上也通过，其余 P1/P2/P3/I1-I4 全红）。
- `pnpm type-check`、`pnpm lint`、`pnpm a11y:check`（7 条 WCAG 2.2 AA 规则、
  3 个场景）通过。
- 全量 `pnpm test`：320 个测试文件 + 2814 个用例通过，1 文件 / 2 用例跳过。

## 5. 遗留风险

- 结算 404 后重取凭证（`battle.vue` 原 :2012-2018 一带）得到的新 token
  不落快照：若在重取后、开局前卸载，旧 token 已不可用、新 token 未快照，
  仍可能泄漏一次扣费。建议后续在同一路径补 pending 快照。
- 进程被杀时不自动退款：快照保留，下次进页面恢复同一 token（不会重复
  扣费）；自动退款只在卸载/异常路径触发。
- 存储不可用时无法落快照，也就没有退款兜底（不阻断开局，测试已覆盖）。
- 未覆盖：真机卸载时序、真实退款金额（服务端逻辑另测）、真实钱包接口。
