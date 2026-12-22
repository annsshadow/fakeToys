# 审批动作面决策备忘：退回/撤回/终止/转办/催办（t429）

- 日期：2026-12-19
- 性质：**只做决策备忘，不改代码**。所有事实按当前字节复核（行号会漂移，以符号为准）。
- 相关既有记录：`2026-12-19-013-approval-actions-batch1.md`（v2 空壳）、
  `2026-12-19-026-approval-actions-return-transfer.md`（退回/转办的契约提案）。

## 1. 逐动作取证（后端 + 前端入口）

| 动作 | 后端端点（当前字节） | 权限 | 状态机前置 | 副作用 | 前端入口 |
|---|---|---|---|---|---|
| 撤回 retract（work） | `POST /work/{id}/retract`（processing routes.rs:53）→ `work_v2_id_retract`（lib.rs:946-987） | 会话必填 + `u4_require_actor(x_work.creator)`（本人或 admin） | **无显式状态机**（未调 `validate_work_action`；`FOR UPDATE` 后直接写） | 事务：`x_work.work_status=retracted` + 该 work 全部 `x_task=cancelled`；无 x_record、无通知 | StartedWorkView「撤回」（:38，实际走 v3 retract 以 task 列表撤回，见下） |
| 撤回 retract（v3，任务级） | `POST .../work/v3/retract`（routes.rs:225 → `u2::work_v3_retract_body`）；`POST /processplatform/assemble/surface/work/v3/retract` → `work_u2_v3_retract` | 会话 + 已办持有（IDOR） | 任务必须存在、同一 job | 事务删除下游 task + 刷 work 时间；返回 `{retracted, job}` | StartedWorkView「撤回」：解析活动任务后调 v3（:38 + 确认框 :67） |
| 终止 terminate | `POST /work/{id}/terminate`（routes.rs:52）→ `work_v2_id_terminate`（lib.rs:892-943） | 会话 + `u4_require_actor(creator)` | `work_actions::validate_work_action(Terminate, work_status)`，终态 403 | 事务：`work_status=terminated`、`end_time=NOW()`、`x_record(terminate, creator=会话人)` | StartedWorkView「终止」（:39，t415） |
| 转办 transfer | `POST /task/{id}/transfer/{person}`（routes.rs:61）→ `task_transfer`（lib.rs:4387-4442） | 会话 + `u4_require_actor(x_task.person)` | 仅 `active/pending/processing`，否则 400 `task status is {}，无法转办` | `x_task.person=new`、`x_record(transfer, creator='system')`、返回 `{id,newPerson}` | ApprovalTaskDetail「转办」（:102，t418） |
| 指派 assignment | processing crate **无实现**；surface 只有 `GET /work/{id}/assignment/manage` → `work_id_assignment_manage`（只 SELECT work 行） | 无（stub） | 无 | 无 | 无 |
| 退回 rollback | `PUT /work/v2/{id}/rollback`（routes.rs:222）→ `work_v2_id_rollback`（lib.rs:1098）→ core（:1060-1095）；`PUT .../workcompleted/{flag}/rollback` → `u2::wc_rollback_flag` | `u4_require_work_owner(x_work.creator)` | **无显式状态机**（`WorkAction::Rollback` 判据存在但 core 未调用） | 读最近 `x_snap` → 写 `x_record(rollback, content=snap_data, creator='system')` → 返回快照；**不恢复 work/task 状态、不改 x_work** | 无 |
| 催办 urge | `GET /task/{id}/urge`（routes.rs:187）→ `task_id_urge`（lib.rs:1511-1556）；`GET .../task/urge/{id}` 同 handler（:107） | 会话 + `u4_require_actors(U4ActorKey::Task)`（= `x_task.person` 或 `x_work.creator`，或 admin） | 已完成/已拒绝/已过期/已取消 → 400「该任务已结束（当前状态：X），无需催办」 | `x_record(urge, creator=会话人, work_id 尽量填)`；不改任务状态；每次调用都插一条（无去重） | StartedWorkView「催办」（:37 + 确认 :66） |
| 催办（touch 批） | `POST .../touch/urge`（routes.rs:206）→ `u2::touch_urge` | `require_admin_opt` | 只选 `active` 且启动 > 24h | 单条 `INSERT … SELECT` 带 `NOT EXISTS`（每个 work 至多一条），原子 | 无（运维批） |

## 2. 逐动作回答

| 动作 | 前端缺失是否 = 用户可见功能缺口？ | 谁有权？ | 失败 400 文案能回显？ |
|---|---|---|---|
| 撤回（v3） | 否（已接） | 持该 job 已办的发起人/办理人 | 是：StartedWorkView 用 `describeFailure` 显示服务端 message |
| 终止 | 否（已接） | work 发起人 / admin | 是（`terminateStatus` 同样走 describeFailure） |
| 转办 | 否（已接，t418） | 任务办理人 / admin | 是（`describeFailure('转办失败', error)`） |
| 催办 | 否（已接在 StartedWorkView） | 任务办理人 / work 发起人 / admin | 是 |
| 退回 rollback | **是，但不是前端能补的缺口**：后端不恢复任何状态 | work 发起人 / admin（现有门） | 后端不会返回有意义的 400（只回快照） |
| 指派 assignment | **是，但后端无实现** | 无 | 无 |

## 3. 推荐

### 现在就接（S/M 缺口）
- **无新增**。五个动作里，后端真实可用的四个（撤回/终止/转办/催办）前端都已接上（t415/t418/StartedWorkView）。这属于「已经有闭环，不要再派重复单」。

### 不接（有意省略，需证据）
- **退回 rollback**：不接。后端 core 只写一条 `x_record` 并回显快照，不恢复 work/task；接按钮就是假交互。证据：`work_v2_id_rollback_core`（lib.rs:1060-1095）无 `UPDATE x_work/x_task`、无 `validate_work_action`。
- **指派 assignment**：不接。processing crate 无路由/实现；surface 的 `work_id_assignment_manage` 只读一行。

### 需产品拍板（附带要补的后端）
1. **退回语义**：目标节点怎么定（显式 `targetActivityId` / `x_snap` 最近快照 / `x_process_transition` 反推）、退回后任务归谁、是否恢复 `x_data`、`task_status` 新值。定了以后：后端实现（事务 + 状态机 + 记录 + 测试）约 2–4 天；前端按钮 + 目标选择 + 确认 + 错误回显约 1 天。
2. **指派语义**：转给「人」还是「岗位/身份」、是否需要理由、原办理人是否可见。定了以后：后端路由 + 权限约 1–2 天；前端人员选择器约 1 天。
3. **撤回的状态机守卫**：`POST /work/{id}/retract` 当前**没有**终态守卫（对已完成 work 仍会把状态改回 retracted 并取消任务）。建议补 `validate_work_action(Retract, work_status)` + 带库用例（成本 ~0.5 天）——这是本轮唯一一个「后端已有真实实现但缺少防御」的点。
4. **转办与催办的 record creator** 目前是 `'system'`（转办）/会话人（催办）。若要审计可追溯，转办应记会话人（成本 ~0.5 天）。

## 4. 门禁

`node scripts/check-docs-integrity.mjs` → EXIT=0（见任务回报）。未改代码，未碰 `.local.keys`，未 git add/commit/push。
