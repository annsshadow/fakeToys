# 审批退回（rollback）真实实现：回上一节点重新审批（t474）

- 日期：2026-12-19
- 用户拍板：退回 = 回到上一节点重新审批，原审批意见保留。
- 范围：`oa4rust/backend/crates/processplatform_service_processing`、`oa4rust/frontend/apps/desktop`、`oa4rust/frontend/packages/apis`。

## 1. 后端（服务层，不是裸 core）

`work_v2_id_rollback_core(pool, session, work_id, reason)`：

1. **状态机守卫**：锁 `x_work FOR UPDATE`，调既有 `work_actions::validate_work_action(WorkAction::Rollback, work_status)`；终态（completed/terminated/retracted/cancelled）→ 403。
2. **权限**：取当前节点审批中的任务（`task_status IN ('active','processing')`，`FOR UPDATE`），`u4_require_actor(x_task.person)` → 非审批人（且非 admin）403；没有审批中的任务 → 400「当前没有审批中的任务，无法退回」。
3. **上一节点**：取 `pp_c_taskcompleted` 里该 work 最近一条（排除当前任务）的 `xactivityUnique`（节点 token）与 `xperson`（原办理人）；再按 token 取历史 `x_task` 行的 `activity/title/application_name`。缺上一节点 → 400。
4. **恢复**：当前任务置 `returned`（**保留行与意见，不删**）；在上一节点新开 `active` 任务给原办理人（带 `application_name`，与前进路径的列口径一致）；`x_work` 保持 `processing`。
5. **记录只增不删**：`x_record(record_type='return', creator=会话人, content=JSON{action,operator,reason,fromTask,fromActivity,fromActivityToken,toTask,toActivity,toActivityToken,toPerson})`。
6. 返回 `{id, returned:true, newTaskId, toActivity, toActivityToken, toPerson}`。

两个入口（`/work/v2/{id}/rollback` 与 `/v2/rollback/{work}/{id}`）都走同一核心，接收可选 body `{reason}`。

## 2. 后端测试与注入反证

新带库用例 `ppsvc_r474_rollback_returns_to_previous_node`：
① 非审批人 → 403；② 合法退回后：当前 task=`returned`、上一节点新 task=`active` 且 person=原办理人、work 仍 `processing`、record 含 operator/reason/目标节点；③ 终态 → 403；④ 无上一节点 → 400。

GREEN：`test result: ok. 1 passed; 0 failed`。

注入反证（去掉状态机守卫，随后还原、SHA256 一致）：
```
thread '…ppsvc_r474_rollback_returns_to_previous_node' panicked at …security_gate_tests.rs:3461:
终态 work 退回必须 403（实际 Err(BadRequest("上一节点标识缺失或与当前节点相同，无法退回"))）
```
（第一次注入未能区分：终态用例当时由非办理人调用，先撞归属门 403；已改为由当前办理人调用后再注入。）

## 3. 前端

- `domainFacades.approvalTaskService.rollbackTask(workId, reason)` → `PUT /processplatform/service/processing/work/v2/{id}/rollback`，body `{reason}`。
- `ApprovalTaskDetail.vue`：可办理态显示「退回」→ 展开面板（**必填原因**）→ 「提交退回」→ `ConfirmDialog` 二次确认 → `submitRollback`：busy 防重、失败 `describeFailure('退回失败', error)` 回显服务端原文、成功后失效详情/待办/工作台并跳回 `backTarget`。

契约测试 `ApprovalTaskDetail.rollback.contract.test.ts`（3 条）：
- RED（把视图临时还原成 HEAD 版本，随后还原、SHA256 一致）：`Test Files 1 failed (1) / Tests 3 failed (3)`；
- GREEN：`Test Files 1 passed (1) / Tests 3 passed (3)`。

## 4. 既有断言同步（未改判据强度）

`tests_projection_backfill.rs` 的生产 `x_task INSERT` 名册：7 → 8（新增 rollback 的上一节点任务），仍逐条断言每处 INSERT 都写 `application_name`；用例名由 `all_seven_production_inserts_set_application_name` 改为 `all_production_inserts_set_application_name`。

`t210_null_row_tests.rs`：旧的 `rollback_null_snap_data_does_not_panic` 已不适用（新实现不再读 `x_snap`），删除该用例；`seed_snap` 辅助函数保留（另两条用例仍用）。

## 5. 门禁退出码

| 命令 | 结果 |
|---|---|
| 容器内 `cargo test --release -p processplatform_service_processing --lib`（一次性 PG + 全量迁移） | 0：`273 passed; 0 failed; 23 ignored` |
| 容器内 `… --lib ppsvc_r474_rollback_returns_to_previous_node -- --ignored` | 0（1 passed） |
| `cargo +1.100.1 check -p processplatform_service_processing --all-targets` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `cd oa4rust && pnpm typecheck` | 0 |
| `cd oa4rust && pnpm exec vitest run`（全量） | 0：`355 files / 2650 tests passed` |
| `python scripts/field_inventory_snapshot.py --check` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git 写操作；一次性 PG 已删除。
