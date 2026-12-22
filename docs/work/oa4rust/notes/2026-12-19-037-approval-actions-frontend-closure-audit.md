# 审批动作面前端闭环复核：详情/我发起的（t469）

- 日期：2026-12-19
- 结论：**后端就绪的动作在前端都已有入口，本轮零代码改动**（任务描述里的「详情只有通过/驳回」「我发起的只有催办」是旧状态）。
- 去重：转办（t418）、终止（t415）、撤回终态守卫（t431）、退回/rollback 契约提案（note 026）。

## 1. 当前字节的实际入口

| 动作 | 后端 | 前端入口（file:line） | 成功/失败反馈 |
|---|---|---|---|
| 通过 / 驳回 | `POST /task/{id}/complete|reject` | `ApprovalTaskDetail.vue:98-99`（`submit('approve'|'reject')`） | 成功失效详情/待办并跳转；失败 `describeFailure` 回显 |
| 转办 / 指派 | `POST /task/{id}/transfer/{person}`（真实：归属门 + 状态机 + 写 person + record） | `ApprovalTaskDetail.vue:107`（t418，含当前处理人、目录选人、二次确认、busy） | 成功 invalidate；失败服务端原文 |
| 催办 | `GET /task/{id}/urge`（真实：只留痕，终态拒绝） | `StartedWorkView.vue:37` + 确认框 `:66` | 状态行显示服务端确认 |
| 撤回 | `POST /work/v3/retract`（真实：task 校验 + IDOR + 事务删任务） | `StartedWorkView.vue:38` + 确认框 `:67` | 状态行；失败原文 |
| 终止 | `POST /work/{id}/terminate`（真实：归属门 + 状态机 + 事务） | `StartedWorkView.vue:39`（t415） | 状态行；失败原文 |
| 抄送 | `POST .../read/work/{workId}` | `StartedWorkView.vue:41` + 抽屉 `:55-63` | 成功失效读端；失败原文 |
| 退回 rollback | `PUT /work/v2/{id}/rollback`（**空壳/半实现**：只读 x_snap、写 record，不恢复状态；`work_v2_id_rollback_core`） | **无（刻意）** | 后端没有可回显的业务态，接按钮就是假交互 |

门面动作方法：`packages/apis/src/domainFacades.ts` 的 `approveTask`/`rejectTask`/`transferTask`/`urgeTask`/`retractTasks`/`terminateWork`。

## 2. 为什么本轮不加按钮

1. **退回（rollback）**：后端 core 只写一条 `x_record` 并回显快照，不恢复 work/task 状态，也没有状态机守卫；目标节点/任务归属语义未定义（note 026 的 6 条待拍板问题）。按任务要求「不要虚构业务规则」，不接。
2. **终止放哪**：终止是 work 级、发起人/admin 侧动作，已放在「我发起的审批」（还带确认与状态回显）。给办理人详情页再加一个，对普通办理人只会是 403，属「不该显示的按钮」。
3. 其余真实动作均已有入口且有失败原文回显。

## 3. 验证

- 既有契约测试（本次复跑）：
  `pnpm exec vitest run apps/desktop/src/views/ApprovalTaskDetail.actions.contract.test.ts apps/desktop/src/views/ApprovalTaskDetail.transfer.contract.test.ts apps/desktop/src/views/StartedWorkView.retract.contract.test.ts`
  → 全部通过（动作栏恰好两个按钮 + 转办接线 + 撤回接线）。
- 没有新增测试：本轮没有新增行为（旧代码已具备入口），按「旧代码无按钮必红」的口径，没有可写红的断言。
- 门禁：`pnpm typecheck`、定向 vitest、`node scripts/check-docs-integrity.mjs` 见任务回报。

未改任何源码；未碰 `.local.keys`；未 git add/commit/push。
