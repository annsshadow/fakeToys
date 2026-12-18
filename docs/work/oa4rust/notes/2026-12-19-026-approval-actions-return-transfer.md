# 审批动作面：退回/转办 后端取证 + 转办前端接线（t418）

- 日期：2026-12-19
- 范围：只读取证后端 + 前端接线（`oa4rust/frontend/apps/desktop`、`packages/apis`）；未改后端。
- 前置：t406/t382 的语义表（`docs/work/cross/notes/2026-12-19-013-approval-actions-batch1.md`）。

## 1. 逐动作取证表

| 动作 | 后端端点（file:line） | 实现状态 | 前端入口（改前） | 状态机前置 | 契约（请求/返回） |
|---|---|---|---|---|---|
| 转办 transfer | `POST /task/{id}/transfer/{person}`（processing routes.rs:61 → lib.rs:4387-4442） | **真实**：会话门、`FOR UPDATE`、`u4_require_actor(task.person)`、状态守卫、`UPDATE x_task SET person`、`x_record(type=transfer)` | **无**（门面无方法、详情页无入口） | 只允许 `active/pending/processing`，否则 400 `task status is {}，无法转办` | 路径参数 `{id, person}`；无请求体；返回 `{id, newPerson}` |
| 退回 return | 无当前路由/handler（`git log -S task_return` 无结果） | **不存在**（历史 note `docs/work/oa4rust/notes/2026-11-08-003-bpmn-gate.md` 记录过一版语义：`POST /task/{id}/return`，task→returned、写 record、前驱 completed/returned 置 pending、work→processing；但代码已不在当前树） | 无 | 未定义 | 未定义 |
| 退回 rollback（work v2） | `GET /work/v2/rollback/{id}`（surface routes.rs:703）、`PUT /work/v2/{id}/rollback`（:1146） | **空壳/半实现**：`work_v2_id_rollback_core`（processing lib.rs:1060-1095）只读最近一条 `x_snap`、写 `x_record(rollback, creator='system')` 并回显 snap_data；**不恢复 work/task 状态**。调用点有 `u4_require_work_owner` | 无 | **无显式状态机**（`work_actions::validate_work_action(Rollback)` 已定义但 core 未调用） | 返回 `snap_data` 或 `{id, rolled_back:false}` |
| 转办 assignment（v2） | `GET /work/{id}/assignment/manage`（:1131）、`/work/assignment/manage/{id}`（:664） | **空壳**：`work_id_assignment_manage`（processing lib.rs:1400-1420）只 SELECT work 行 | 无 | 无 | `IdTimeRow` |
| 终止 terminate | `POST /work/v2/{id}/terminate`（:1155）等 | **真实**（processing lib.rs:892-943：归属门 + 状态机 + 事务写）；前端已由 t415 接上 | 有 | 终态拒绝 | 返回 work JSON |

结论：**后端真实可用而前端无入口的只剩「转办」**；「退回/rollback/assignment」是后端缺口（无状态机语义或空壳）。

## 2. 已实施：转办前端接线

- `packages/apis/src/domainFacades.ts`：`approvalTaskService.transferTask(taskId, person)` →
  `api.post('/task/${encodeURIComponent(taskId)}/transfer/${encodeURIComponent(person)}', null)`。
- `apps/desktop/src/views/ApprovalTaskDetail.vue`：
  - 「转办」按钮（不可办理/提交中禁用）展开面板；面板内输入人员标识 + 「确认转办」；
  - `submitTransfer()`：空目标人 / 不可办理 / 在途时直接返回；失败 `describeFailure('转办失败', error)` 回显服务端 message 原文；成功后清输入、提示「已转办给 X」并失效详情与待办查询。
  - 面板默认收起（`v-if="transferOpen"`），不污染表单字段的 input 计数（R538/R547 的运行时断言保持原样）。
- 新契约测试 `views/ApprovalTaskDetail.transfer.contract.test.ts`（4 条）。

## 3. RED → GREEN 原文

先写测试、未实现时实测（RED）：
```
❯ ApprovalTaskDetail.transfer.contract.test.ts (4 tests | 4 failed)
  × 门面走真实端点 POST /task/{id}/transfer/{person}
  × 有转办入口，且带防重复提交与可办理守卫
  × 失败回显服务端原文（describeFailure），成功后刷新详情与待办
  × 目标人为空时不发请求
AssertionError: expected '…' to match /transferTask:\s*\(taskId: string, per…/
AssertionError: expected '…' to contain 'data-testid="task-transfer"'
```
实现后（GREEN）：
```
✓ ApprovalTaskDetail.transfer.contract.test.ts (4 tests)
✓ ApprovalTaskDetail.actions.contract.test.ts (3 tests)
Test Files  2 passed (2)
     Tests  7 passed (7)
```
中途曾把面板做成常驻，导致 R538③④ 与 R547③ 的 input 计数红（`expected … to have a length of 1 but got 2`、`expected 3 to be 2`）；改成默认收起后这 3 条原样恢复为绿，未改它们的判据。

## 4. 契约提案（退回 / rollback / assignment）与待拍板

可确定的：
- 归属：`x_work.creator`（发起人）或 admin，复用 `u4_require_work_owner` / `u4_require_actor`。
- 状态机：终态（completed/terminated/retracted/cancelled）一律拒绝（`work_actions::validate_work_action` 已存在）。
- 记录：`x_record(record_type, content, creator=会话人)`，creator 不用 'system'。
- 错误码：权限 403、终态 403/409、参数错 400、目标不存在 404。

待拍板（不得臆造）：
1. **退回的目标节点如何确定**：由调用方显式传 `targetActivityId`？由 `x_snap` 最近快照决定？由 `x_process_transition` 的 from/to 反推？
2. **退回后的任务归属**：回到上一节点的原办理人，还是发起人，还是重新分派？
3. **是否恢复 `x_data` 表单数据**（快照里有 snap_data，但不清楚是否是权威来源）。
4. **转办语义**：转给「人」还是「岗位/身份」？是否需要理由字段？原办理人是否保留可见？
5. 退回/转办的 record_type 与前端展示文案。
6. 是否需要 `x_task.task_status` 新状态（returned?），及对统计/待办谓词的影响。

测试矩阵建议：非属主 403、终态拒绝、正常流转（状态+记录+时间戳）、目标节点非法 400、重复调用幂等。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm exec vitest run`（全量） | **EXIT=0**：Test Files 349 passed (349) / Tests 2635 passed (2635) |
| `pnpm typecheck` | EXIT=0 |
| `pnpm lint` | EXIT=1：80 条既有 format 警告（docs/*、sdk/mobile tsconfig 等，与本改动无关） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

后端未改，故未跑 cargo 门禁与带库测试；前端未引入新依赖。
