# 审批动作面审计：退回/撤回/终止/转办（t406）

- 日期：2026-12-18
- 只读取证 + 前端接线评估。**未改前端**（后端就绪的动作已全部有入口）；未动服务端。
- 相关既有记录：`docs/work/cross/notes/2026-12-19-013-approval-actions-batch1.md`、
  `views/StartedWorkView.vue:116-118`、`packages/apis/src/domainFacades.ts:122`、
  `views/ApprovalTaskDetail.actions.contract.test.ts`、`views/StartedWorkView.retract.contract.test.ts`。

## 1. 动作 × 端点 × 前端入口 × 状态机 × 契约

| 动作 | 后端端点（file:line） | 实现状态 | 前端入口 | 状态机前置 | 契约（请求/返回） |
|---|---|---|---|---|---|
| 撤回 retract v2 | GET `/work/v2/retract/{id}`（routes.rs:701）、PUT `/work/v2/{id}/retract`（:1144）、GET `/work/v2/retract/mockputtopost/{id}`（:702） | **空壳**：`work_v2_id_retract`（work.rs:1096-1116）只 SELECT work 行；mock 版（:1119-1153）只 `UPDATE PP_C_WORK SET xupdateTime=NOW()` | 无（刻意） | **无任何 task/work 状态校验** | 返回 IdTimeRow；无真实状态变更 |
| 撤回 retract v3 | POST `/work/v3/retract`（routes.rs:1344） | **真实**：`work_u2_v3_retract`（work.rs:1751+）校验 `retractTaskList` 非空、task 存在、同一 job、IDOR（请求者须持该 job 已办），事务内删下游 task + 碰 work 时间 | **有**：StartedWorkView.vue:38 撤回按钮 + :67 二次确认 + :129-148 doRetract | 调用方解析当前活动 task；已完成的 work 前端拒绝（:124） | 请求 `{retractTaskList: string[]}`；返回 `{retracted, job}` |
| 终止 terminate v2 | GET `/work/v2/terminate/{id}`（:705）、POST `/work/v2/{id}/terminate`（:1155）、GET `/work/v2/terminate/manage/{id}`（:706） | **空壳**：`work_v2_id_terminate` / `_manage`（work.rs:1216-1259）只 SELECT | 无 | **无** | IdTimeRow |
| 终止 terminate（core-express） | GET `/processplatform/work/terminate/{id}`（processplatform_core_express/lib.rs:270） | **半实现**：`work_terminate`（:38-88）有属主/admin 门并 `UPDATE x_work SET work_status='terminated'`，但**不关闭 task、无原因入参、无状态机前置** | 无（门面无此方法） | 仅属主/admin | 返回 `{id, workStatus, result}` |
| 退回 rollback v2 | GET `/work/v2/rollback/{id}`（:703）、PUT `/work/v2/{id}/rollback`（:1146）、mock（:704/:1147） | **空壳**：work.rs:1156-1213 | 无 | **无** | IdTimeRow |
| 退回 workcompleted | GET/PUT `/workcompleted/rollback/{flag}`（:718/:1176） | **空壳**：workcompleted.rs:509-529 | 无 | **无** | IdTimeRow |
| 转办 assignment | GET `/work/{id}/assignment/manage`（:1131）、`/work/assignment/manage/{id}`（:664）、workcompleted 同族（:721/:1169） | **空壳**：work.rs:1400-1420 | 无 | **无** | IdTimeRow |
| 催办 urge | GET `/task/{id}/urge`（service_processing routes.rs:187） | **真实**：`task_id_urge`（service_processing lib.rs:1478+）只留痕 x_record，不改任务状态，已完成/拒绝/过期显式拒绝 | **有**：StartedWorkView.vue:37 催办 + :66 确认 | 已完成不给催办（:39 提示） | 无请求体；返回 ActionResult |

## 2. 缺口排序（后端存在且前端无入口的不再存在）

1. **终止（terminate）**：最大。core-express 只翻 `x_work.work_status`，task 不变 → 终止后待办仍活跃（不一致），且没有原因字段。需要后端补 task 状态机后再接前端。
2. **退回（rollback）**：全空壳。
3. **转办（assignment）**：全空壳。
4. **撤回 v2**：空壳（v3 已真实且已接）。
5. **core-express 撤回**：`work_retract`（lib.rs:91-126）只读却返回 `workStatus:"retracted"` 与 `previousStatus`，不改库 —— **假成功**，属后端缺陷。

结论：**前端侧没有「后端就绪但无入口」的动作**，因此本轮没有新增按钮；现有 `ApprovalTaskDetail` 动作栏恰好两个按钮的约定（`ApprovalTaskDetail.actions.contract.test.ts`）与 StartedWorkView 的撤回/催办实现保持不变。

## 3. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm exec vitest run apps/desktop/src/views/ApprovalTaskDetail.actions.contract.test.ts apps/desktop/src/views/StartedWorkView.retract.contract.test.ts` | EXIT=0（2 files / 7 tests passed） |
| `pnpm exec vitest run`（全量） | **EXIT=0**：`Test Files 347 passed (347)` / `Tests 2627 passed (2627)` |
| `pnpm typecheck` | EXIT=0 |
| `pnpm lint` | **EXIT=1，但与本次无关**：80 条 format 警告分布在 20+ 个既有文件（docs/FAQ.md、docs/audits/*、docs/ops/*、frontend/packages/sdk/tsconfig.json、mobile/tsconfig.json 等）；本任务改动/新增的文件不在其中（grep 无命中）。未去修（不在本任务边界）。 |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

未引入新依赖；未动服务端；未碰真值文件；未 git 写操作。
