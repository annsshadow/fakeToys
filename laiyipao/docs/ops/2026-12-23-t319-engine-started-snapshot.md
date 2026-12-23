# t319：引擎建成即转非 pending 快照语义

> 元数据补录（t396，来源：团队任务记录与提交历史）：
> 任务 t319 · attempt d19946ba-0372-4dd3-bb3c-587aa4d557d0 · 执行主体 lyp-owner · 日期 2026-12-23 · 状态 completed。
> 独立结果：t331 独立验收 → PASS（lyp-verifier）；其余不可证字段不填。

- 任务：t319（来自 t318 补充探针）
- 目录：laiyipao/miniapp

## 1. 问题

开局流程里快照原本要等 `getCanvas`/渲染就位后才从 pending 转「战斗中」。
若引擎已构造并 `start()`、但画布查询尚未返回时卸载页面，`onUnload` 会按
pending 快照退款并清空快照：资源不丢，但与「战斗已开始、卸载应保留快照
以便恢复」的语义相反，存在「引擎已建成 → 又走未开局退款」的窗口。

## 2. 依据

- 快照在 `startBattle` 成功后先落 pending（battle.vue:2031-2033），
  旧的「转战斗中」写在 `startRenderer` 之后（原 battle.vue:2123-2129）。
- `onUnload` 调 `refundUnstartedToken('unload')`，只退 pending 快照
  （battle.vue:1405-1420、2506-2521）。
- `startRenderer` 在 `await getCanvas()` 期间页面可能已卸载
  （battle.vue:1922-1926），这正是窗口所在。

## 3. 改动

`laiyipao/miniapp/src/pages/battle/battle.vue`：把「快照转战斗中」
（`saveTokenSnapshot(token, levelId)`，恢复路径则 `clearTokenSnapshot()`）
移到 `eng.start()` 之后、`startRenderer` 之前，并删除渲染后的旧块。
未开局路径（startBattle 失败、未装备技能、引擎构造/start 抛错）仍保持
pending，由 `refundUnstartedToken` 幂等退款；已卸载时不写回，避免复活
刚退过款的 token。

`laiyipao/miniapp/src/pages/battle/battle.test.ts`：新增 describe
「引擎建成后的快照语义（t319）」1 个用例：画布查询挂起时卸载 →
不调用 `abandonBattle`、快照保留且 `pending=false`。

## 4. 验证

- RED（修复前）：用例失败 —— 卸载时 `abandonBattle` 被调用 1 次。
- 修复后 `pnpm vitest run src/pages/battle/battle.test.ts`：110/110 通过
  （t311 的 P1-P3/I1-I5/S1/S2、t317 的 S1-S3、t312 的 12 条均不回归）。
- `pnpm type-check`、`pnpm lint`、`pnpm a11y:check`（7 条 WCAG 2.2 AA 规则、
  3 个场景）通过。

## 5. 遗留风险

- 同一窗口的降级定时器问题（卸载后仍可能起 fallback 循环）是父提交既有
  问题，不在本任务范围。
- 快照转「战斗中」后，若画布查询失败/抛错，错误面板会显示但快照保留；
  下次进页面按恢复路径继续（既有 C14 语义）。
- 真机上的卸载时序仍无法在本仓验证。
