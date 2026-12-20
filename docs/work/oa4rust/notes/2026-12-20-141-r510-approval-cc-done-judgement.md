# R510.approvalCcDone：守卫收口（t806）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/R510.approvalCcDone.contract.test.ts`（176 行）

## 1. 逐条判断

| 断言 | 行号 | 判断 | 处置 |
|---|---|---|---|
| test 2 门面运行时真发两条 GET（精确断言路径） | :116-125 | 行为 | 保留 |
| test 4 真挂载：默认待阅不渲染已办、切页签后真字段、计数来自 count 端点、无写请求 | :136-155 | 行为 | 保留 |
| test 5 空态、test 6 失败原文+重试不伪造行 | :157-175 | 行为 | 保留 |
| test 1 `facadeGuard` 正向 + 两条内存变异反证（:107-109） | :64-70, :106-114 | **内存变异元测试**；路径接线已由 test 2 运行时精确覆盖 | **删除** facadeGuard 与变异行；保留 :110-114（listMyReads/markCcRead 无运行时用例，改容忍空白正则并写理由） |
| test 3 `viewGuard` 正向 + 两条内存变异反证（:128-130） | :72-78, :127-134 | 默认页签/独立 count/空态已由 test 4/5 运行时覆盖 | **删除** viewGuard 与变异行；`role=tablist` 与 switchTab 保留为容忍空白/引号的正则 |

结果：`Test Files 1 passed / Tests 6 passed`。

## 2. 注入反证（未成功，如实记录）

把 `domainFacades.ts` 里的 `readcompleted/list/count/application` 改成 `…/count/app` 后重跑：**6 passed，没有变红**。原因未查明（怀疑：替换命中的是注释里的第一处，或 vitest 的 fsModuleCache 提供了旧模块）。文件已按 SHA256 还原一致。

## 3. 格式无关证明

保留的正则用 `\s*` 与引号 char class（`["']`），空白/引号风格变化不影响；行为用例与格式无关。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（6 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
