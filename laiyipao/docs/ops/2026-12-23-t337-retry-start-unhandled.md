# t337：retryStart 同步抛错的 unhandled rejection

> 元数据补录（t396，来源：团队任务记录与提交历史）：
> 任务 t337 · attempt 1bbf8110-7f6f-4bf2-8421-090dc08ad176 · 执行主体 lyp-owner · 日期 2026-12-23 · 状态 completed。
> 独立结果：t338 独立验收 → PASS（lyp-verifier）；其余不可证字段不填。

- 任务：t337（收口 t336 指出的非阻断残余）
- 目录：laiyipao/miniapp

## 1. 问题

t324 把 `starting` 的复位挂到 `void setup().finally(...)`。若 `setup` 在它
自己的 `try` 之前抛错（同步抛或首个 await 之前的分支拒绝），`.finally` 会
复位 `starting`，但返回的 promise 仍然是被拒绝且无人处理的
unhandled rejection，错误也不会出现在页面上。

## 2. 依据

- `setup` 的 `try` 从申请凭证处才开始；之前有 `uni.getSystemInfoSync()`、
  `nextTick`、`attachStageResizeObserver`、`syncCanvasSize`、登录等步骤。
- 画布查询本身不是好的触发点：`scopedSelectorQuery()` 内部
  try/catch 并回 null（battle.vue:757-771），`measureStageBox` 也在
  Promise executor 里兜底（battle.vue:809-821）——不会让 setup 拒绝。
  同步取系统信息抛错则是真实的 pre-try 抛出点。

## 3. 改动

`laiyipao/miniapp/src/pages/battle/battle.vue`：`retryStart` 改为
`void setup().catch((e) => { startError.value = friendlyError(e) }).finally(...)`。
错误先上屏，再复位 `starting`；不吞错误（仍保留原始 message）。

`laiyipao/miniapp/src/pages/battle/battle.test.ts`：新增 describe
「retryStart 同步抛错兜底（t337）」1 个用例：正常开局后让
`getSystemInfoSync` 抛错并触发重试 → 页面显示错误文案、重试按钮
`aria-disabled=false`、监听 `process.on('unhandledRejection')` 计数为 0。

## 4. 验证

- RED（临时 stash 掉 battle.vue 的修复）：用例失败于
  `expected ... to contain '系统信息不可用'`（错误未上屏；rejection 无人处理）。
- 修复后 `pnpm vitest run src/pages/battle/battle.test.ts`：112/112 通过。
- `pnpm type-check`、`pnpm lint`、`pnpm a11y:check`（7 条 WCAG 2.2 AA 规则、
  3 个场景）通过。

## 5. 遗留风险

- `onLoad` 直接 `await setup()`：同样的 pre-try 抛错在初始加载路径仍会
  拒绝 hook 的 promise。本任务只收口 retryStart；建议后续统一让 setup
  自身不拒绝（或 onLoad 同样兜底）。
- 真机上的卸载/重试时序仍无法在本仓验证。
