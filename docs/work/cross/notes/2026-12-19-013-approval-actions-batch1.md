# 审批动作面补齐（batch 1）：撤回/终止/退回的语义核对与前端闭环

- 日期：2026-12-18（工作树取证时间）
- 任务：t382（来源：t380 线上对标候选①）
- 范围：`oa4rust/frontend/packages/apis/src/`、`oa4rust/frontend/apps/desktop/src/views/`、本文件
- 结论：**4 个 v2 动作（retract/rollback/terminate/terminate_manage）全是空壳，不做按钮**；
  唯一真实动作是 `POST /work/v3/retract`，已接到「我发起的审批」页并配可证伪测试。

## 1. 逐动作语义表（全部有 file:line 证据）

所有 v2 动作的入参路径 `{id}` 都是 **workId**（handler 直接 `WHERE xid = $1` 查 `PP_C_WORK`），不是 taskId。

| 动作 | 路由 | handler | 实际行为 | 权限门 | 前置状态 | 重复调用/错误 |
|---|---|---|---|---|---|---|
| retract | `PUT /work/v2/{id}/retract`（`routes.rs:1142`） | `work_v2_id_retract`（`work.rs:1096-1116`） | **空壳**：只 `SELECT xid, xcreateTime, xupdateTime FROM PP_C_WORK WHERE xid=$1` 后原样返回；不删任务、不改状态 | **无**（连 session 都没有） | 无 | work 不存在 → HTTP 200 + `ActionResult::error("work not found")`；存在则永远「成功」但什么都不发生 |
| retract（mock） | `POST .../retract/mockputtopost`（`routes.rs:1143`） | `work_v2_id_retract_mockputtopost`（`work.rs:1119-1153`） | 仅 `UPDATE PP_C_WORK SET xupdateTime=NOW()` | `u4_require_work_actor`（`:1124`） | 无 | 同上；重复调用只是再刷一次时间 |
| rollback | `PUT /work/v2/{id}/rollback`（`routes.rs:1144`） | `work_v2_id_rollback`（`work.rs:1156-1176`） | **空壳**（同 retract） | **无** | 无 | 同上 |
| rollback（mock） | `POST .../rollback/mockputtopost`（`routes.rs:1145`） | `work_v2_id_rollback_mockputtopost`（`work.rs:1179-1213`） | 仅刷 `xupdateTime` | `u4_require_work_actor`（`:1184`） | 无 | 同上 |
| terminate | `POST /work/v2/{id}/terminate`（`routes.rs:1153`） | `work_v2_id_terminate`（`work.rs:1216-1236`） | **空壳** | **无** | 无 | 同上 |
| terminate_manage | `GET /work/v2/terminate/manage/{id}`（`routes.rs:1154`） | `work_v2_id_terminate_manage`（`work.rs:1239-1259`） | **空壳**（GET 也只回 id/时间） | **无** | 无 | 同上 |
| v3 retract | `POST /work/v3/retract`（`routes.rs:1342`） | `work_u2_v3_retract`（`work.rs:1751-1821`） | **真实**：校验任务存在且同 job（`:1762-1780`）→ 校验请求者持有该 job 的已办（IDOR，`:1786-1796`）→ 事务内 `DELETE pp_c_task` + 刷 work 时间并 commit（`:1798-1816`） | 会话门 `u4_require_session`（`:1756`）+ 已办持有校验 | 任务必须存在；同一 job | 空列表 → `retractTaskList is required`；任务缺失 → `task not found`；跨 job → `tasks must belong to the same job`；无已办 → `taskCompleted not found`；成功 → `{retracted, job}`（`work.rs:1818`） |
| v3 retract stage | `GET /work/v3/retract/stage/job/{job}`（`routes.rs:1156`） | `work_v3_retract_stage_job_job`（`work.rs:1308-1328`） | **空壳** | **无** | 无 | 同上 |

注意：错误都是 **HTTP 200 + `ActionResult::error` 信封**（不是 4xx），只有权限门才出真 401/403。

## 2. 暴露决定与理由

| 视图 | 动作 | 决定 |
|---|---|---|
| `ApprovalTaskDetail.vue`（当前办理人详情页） | retract / rollback / terminate | **不加按钮**。四个动作都是空壳（无状态变更、无权限门），加了就是无效按钮/假交互；且 terminate 属管理视角、retract 属发起人视角，对当前办理人本就不合法。既有驳回/审批通过保持不变。 |
| `StartedWorkView.vue`（我发起的审批） | 撤回（v3 retract） | **加按钮**。这是唯一有真实后端逻辑的撤回路径，且是发起人侧动作：取该 work 的活动任务 → `POST /work/v3/retract {retractTaskList}`。已完成事项禁用并给原因。 |
| manage/terminate 视图 | terminate_manage | 不加：GET 也是空壳，没有可用数据。 |

## 3. 改了哪些文件

| 文件 | 改动 |
|---|---|
| `oa4rust/frontend/packages/apis/src/domainFacades.ts` | `approvalTaskService` 追加 `retractTasks(taskIds)` → `guardEnvelope(api.post('/processplatform/assemble/surface/work/v3/retract', { retractTaskList: taskIds }))`；既有 approve/reject/urge 未动 |
| `oa4rust/frontend/apps/desktop/src/views/StartedWorkView.vue` | 行内「撤回」按钮（已完成禁用）+ 确认框 + `retractStatus` 状态行；复用 `requireSuccess` / `describeFailure` |
| `oa4rust/frontend/apps/desktop/src/views/StartedWorkView.retract.contract.test.ts` | 新增 4 条可证伪测试（按钮存在性/端点与 body/400 文案回显/无任务不发请求） |
| `oa4rust/frontend/apps/desktop/src/views/ApprovalTaskDetail.actions.contract.test.ts` | 新增 3 条源码契约（保留 approve/reject；action-bar 恰 2 个按钮；不引入空壳动作） |
| `docs/work/cross/notes/2026-12-19-013-approval-actions-batch1.md` | 本文件 |

## 4. RED → GREEN 原文

先把测试写好、旧代码（无「撤回」按钮）上实测：

```
 ❯ frontend/apps/desktop/src/views/StartedWorkView.retract.contract.test.ts (4 tests | 4 failed) 276ms
AssertionError: expected null not to be null
      Tests  4 failed (4)
```

实现后（含把按钮临时删掉再确认一次，得到上面同一条断言）：

```
 Test Files  1 passed (1)
      Tests  4 passed (4)
```

定向契约测试（详情页）：

```
 ✓ frontend/apps/desktop/src/views/ApprovalTaskDetail.actions.contract.test.ts (3 tests) 3ms
```

## 5. 验证命令与结果

```
$ cd oa4rust && pnpm typecheck
frontend/apps/desktop typecheck: Done（全部 workspace Done）   # exit 0

$ cd oa4rust && pnpm exec vitest run apps/desktop/src/views/ApprovalTaskDetail
 ✓ ApprovalTaskDetail.actions.contract.test.ts (3 tests)          # exit 0

$ cd oa4rust && pnpm exec vitest run packages/apis/src/domainFacades.error-envelope.test.ts
 ✓ (2 tests)                                                      # exit 0
```

## 6. 未做的动作与理由

- retract / rollback / terminate / terminate_manage（v2）与 retract/stage：**后端是空壳**（见 §1），做按钮只会产生「点了成功但什么都没发生」的假交互。
- 赛季/前端其它视图不在本任务范围。
- 没有改后端：本任务边界是前端 + note；若要补齐这些动作，应在后端任务里先实现真实状态机与权限门。
