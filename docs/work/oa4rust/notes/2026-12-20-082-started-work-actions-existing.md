# 「我发起」页的撤回/终止入口复核：已存在（t644）

- 日期：2026-12-20
- 结论：**已实现且有测试覆盖，零代码改动**（本 note 之外未写仓库）。
- 路径澄清：仓库里没有 `oa4rust/web/src`；桌面端页面在
  `oa4rust/frontend/apps/desktop/src/views/StartedWorkView.vue`。

## 1. 现有入口（StartedWorkView.vue）

| 动作 | 按钮 | 确认 | 在途/防重 | 失败反馈 | 成功刷新 |
|---|---|---|---|---|---|
| 催办 | `:37` | `ConfirmDialog :68` | 状态行 | 服务端原文 | invalidate |
| 撤回 | `:38` | `ConfirmDialog :69`（`tone=danger`、`:busy="retractBusy"`） | `retractBusy`（`:136` 守卫、`finally :155`） | `describeFailure('撤回失败', error)`（:155） | invalidate（:151-153） |
| 终止 | `:39` | `ConfirmDialog :70`（`tone=danger`、`:busy="terminateBusy"`） | `terminateBusy` | 服务端原文 | invalidate |
| 抄送 | `:41` | 抽屉 | `ccBusy` | 原文 | invalidate |

状态守卫：已完成的行走「不能撤回 / 无需催办」的禁用或提示（`:130`），终止对终态行禁用。

## 2. 现有测试（9 条，全绿）

`StartedWorkView.retract.contract.test.ts`：
① 未完成行有撤回、已完成禁用并给原因；② 点击→确认→`POST /work/v3/retract` body `{retractTaskList:[task-1,task-2]}`；
③ 服务端 400 文案原样回显；④ 没有活动任务时不发请求；⑤ 连点确认只发一次。

`StartedWorkView.terminate.contract.test.ts`：
① 未完成行可点、终态行禁用并给原因；② 点击→确认→只发一次 `POST /work/work-1/terminate`；
③ 失败原样回显且不自动重发；④ 成功后该行变终态并刷新列表。

任务要求的「按钮→确认→调用→成功刷新 / 失败文案 / 不可操作不显示 / 双击只发一次」全部已有断言，因此没有可写的新红用例（也不造假）。

## 3. 门禁

| 命令 | 退出码 |
|---|---|
| `pnpm exec vitest run` 两个 StartedWorkView 契约测试 | 0（2 files / 9 tests passed） |
| `pnpm typecheck` | 0 |
| `pnpm lint`（biome） | **1**：82 条既有 format warning（与我本轮无关；本轮未改前端源文件） |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git 操作。
