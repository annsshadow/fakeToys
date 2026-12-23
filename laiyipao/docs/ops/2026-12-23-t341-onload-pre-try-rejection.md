# t341：onLoad 入口 pre-try 拒绝收口

> 元数据补录（t396，来源：团队任务记录与提交历史）：
> 任务 t341 · attempt 7d9a0c2b-e26d-4d27-9ad2-0bb3d80e9b78 · 执行主体 lyp-owner · 日期 2026-12-23 · 状态 completed。
> 独立结果：不可证（独立验收 t346 仍 pending），不得硬填；t346 完成后补录。

- 任务：t341（接 t337 遗留）
- 目录：laiyipao/miniapp

## 1. 问题

`onLoad` 直接 `await setup()`。若 `setup` 在自身 `try` 之前抛错（同步抛或
首个 await 前的分支拒绝），onLoad 的 async 回调返回被拒绝的 promise 且
无人处理：unhandled rejection，页面上也没有任何错误提示。

## 2. 依据

- `setup()` 的调用点只有两处：`onLoad`（battle.vue:2522）与
  `retryStart`（battle.vue:2158，t337 已兜底）。
- `setup` 的 `try` 从申请凭证处开始；之前的 `uni.getSystemInfoSync()`、
  `nextTick`、`attachStageResizeObserver`、`syncCanvasSize`、登录都可能抛。
- 画布查询不会让 setup 拒绝：`scopedSelectorQuery()` 内部已 try/catch 回
  null（battle.vue:757-771）。

## 3. 改动

`laiyipao/miniapp/src/pages/battle/battle.vue`：onLoad 改为
`try { await setup() } catch (e) { startError.value = friendlyError(e); starting.value = false }`。
与 retryStart 同一口径，错误上屏、可重试；不吞原始 message。

`laiyipao/miniapp/src/pages/battle/battle.test.ts`：新增 describe
「onLoad 入口 pre-try 拒绝兜底（t341）」1 个用例：
1. 初始加载时 `getSystemInfoSync` 同步抛错 → 错误文案上屏、重试按钮
   `aria-disabled=false`、`process.on('unhandledRejection')` 计数 0；
2. 恢复系统信息后点重试 → 正常开局（证明按钮确实可用）。

## 4. 验证

- RED（修复前）：用例失败于
  `expected ... to contain '系统信息不可用'`（错误未上屏）。
- 修复后 `pnpm vitest run src/pages/battle/battle.test.ts`：113/113 通过
  （t311/t312/t317/t319/t324/t337 既有语义无回归）。
- `pnpm type-check`、`pnpm lint`、`pnpm a11y:check`（7 条 WCAG 2.2 AA 规则、
  3 个场景）通过。
- 本任务未使用 Docker，无容器/镜像/卷需要清理。

## 5. 遗留风险

- `setup` 本身仍可能拒绝（入口各自兜底）；新增调用点时需沿用同一口径，
  或后续让 `setup` 自身永不拒绝。
- 真机上的加载/重试时序仍无法在本仓验证。
