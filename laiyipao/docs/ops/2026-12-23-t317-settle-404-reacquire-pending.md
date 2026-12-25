# t317：结算 404 重取凭证的 pending 快照

> 元数据补录（t396，来源：团队任务记录与提交历史）：
> 任务 t317 · attempt 4a9e7643-4edd-490b-a9f5-a19c8f62d162 · 执行主体 lyp-owner · 日期 2026-12-23 · 状态 completed。
> 独立结果：t329 独立验收 → PASS（lyp-verifier）；其余不可证字段不填。

- 任务：t317（补 t311 遗留）
- 目录：laiyipao/miniapp

## 1. 问题

结算遇 404 `not_found` 时会重取一次同关凭证再重报（`battle.vue` settle 的
`isInvalidBattleToken` 分支）。`startBattle` 是一次**新的真实扣费**，但新
token 到手后没有落 pending 快照：若重报尚未落定就卸载页面（或重报失败后
离开），`onUnload` 的 `refundUnstartedToken` 只认 `pending` 快照，这枚新
token 的扣费就漏退了。

## 2. 依据

- `saveTokenSnapshot(bt, levelId, pending)` 接收完整的 `BattleTokenResp`；
  `peekTokenSnapshot`/`refundUnstartedToken` 只在 `snap.pending` 时退
  （battle.vue:1405-1420），`refundedTokenIds` 去重保证并发只发一次请求。
- `onUnload` 调 `void refundUnstartedToken('unload')`（battle.vue:2506-2521）。
- 重报成功路径在 `settle` 里 `clearTokenSnapshot()`（battle.vue:2251），
  不会误退已结算的 token。

## 3. 改动

`laiyipao/miniapp/src/pages/battle/battle.vue`：重取成功后立即
`saveTokenSnapshot(bt, levelId.value, true)`，再带新 token 重报；重报成功
沿用既有 `clearTokenSnapshot()`，重报失败/中途卸载由 `refundUnstartedToken`
幂等退款。

`laiyipao/miniapp/src/pages/battle/battle.test.ts`：新增 describe
「结算 404 重取凭证的退款兜底（t317）」3 个用例：
- S1 404 重取成功后立即卸载：快照是新 token 的 pending，恰好一次
  `abandonBattle(88)`，快照清除；
- S2 重报失败后卸载：同样恰好退一次；
- S3 重报成功：快照清除且不退款（R151 既有行为不回归）。

## 4. 验证

- RED（stash `battle.vue` 回旧代码）：S1/S2 失败、S3 通过
  （S3 钉的是既有行为，不依赖修复）。
- 修复后 `pnpm vitest run src/pages/battle/battle.test.ts`：109/109 通过
  （t311 的 P1-P3/I1-I5/S1/S2 与 t312 的 12 条全部不回归）。
- `pnpm type-check`、`pnpm lint`、`pnpm a11y:check`（7 条 WCAG 2.2 AA 规则、
  3 个场景）通过。

## 5. 遗留风险

- 重报失败后快照保持 pending，用户可以手动重试结算（token 仍有效）或
  卸载退款；进程被杀不会自动退款（与 t311 同口径，下次进页面可恢复/退回）。
- 存储不可用时快照写失败 → 没有退款兜底（与 t311 的降级一致）。
- 真机上的卸载时序（onUnload 内异步退款是否来得及）仍无法在本仓验证。
