# 审批动作面前端闭环：取证结论（t762）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 结论：**前端闭环已经存在**，本单无需补按钮。零代码改动。

## 1. 后端动作端点 ↔ 前端按钮/封装 差距表

| 动作 | 后端（已审计过的位置） | 前端按钮 | 前端 API 封装 | 差距 |
|---|---|---|---|---|
| 审批通过 | `processing` `POST /task/{id}/complete` | `ApprovalTaskDetail.vue:104` | `approveTask` `:355` | 无 |
| 驳回 | `processing` `POST /task/{id}/reject` | `:103` | `rejectTask` `:356` | 无 |
| 退回 | `processing` rollback 路径 | `:145`（确认框 `:153`） | `rollbackTask` `:479` | 无 |
| 指派/转办 | `processing` `POST /task/{id}/transfer/{person}`（t441） | `:112`（人员选择器 `:114`） | `transferTask` `:440` | 无 |
| 催办 | `processing` `GET /task/urge/{id}` / `POST /touch/urge` | `StartedWorkView.vue:37` | `urgeTask` `:213` | 无 |
| 撤回 | `processing` `POST /work/{id}/retract`（t431 终态守卫） | `:38` | `retractTasks` `:149` | 无 |
| 终止 | `processing` `POST /work/{id}/terminate` | `:39` | `terminateWork` `:186` | 无 |
| 抄送 | `addCcPersons` 族 | `:41`（面板 `:64`） | `:280` | 无 |

## 2. 适用面判定

- **待办详情**（ApprovalTaskDetail）：通过 / 驳回 / 退回 / 指派转办 —— 都是「当前办理人」或 admin 的动作，已闭环。
- **我发起**（StartedWorkView）：催办 / 撤回 / 终止 / 抄送 —— 都是「发起人」的动作，已闭环。
- 待办详情**不应**有撤回/终止（那是发起人动作）；我发起**不应**有通过/驳回。所以「详情补退回/撤回/终止」里只有「退回」适用，而它已存在。

## 3. 契约测试覆盖

- `ApprovalTaskDetail.actions.contract.test.ts`（note 112）、`.rollback`（note 113）、`.transfer`（note 114）
- `R487.startProcess.contract.test.ts` + `R487.startProcess.behavior.test.ts`（发起与提交）
- `R536.startedWorkStatus.contract.test.ts`（我发起的行状态与催办禁用）
- `R617.startedWorkTitleReadable.contract.test.ts`（催办/抄送按钮可读性）

## 4. 为什么没有代码改动

前提「前端未闭环」在当前字节上不成立（已逐行取证）。按「不凑数」原则不新增按钮、不改测试。

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest | SKIP（零代码改动） |
| `pnpm typecheck` | SKIP（零代码改动） |
| `node scripts/check-docs-integrity.mjs` | 0 |
