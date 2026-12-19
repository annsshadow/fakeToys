# 转办语义对账：已实现「转移所有权、原办理人不可见」

- 日期：2026-12-19
- 任务：t487（用户 2026-12-19 拍板：转办 = 转移所有权，原办理人不再可见该待办）
- 结论：**当前实现已符合拍板语义，未改代码**（按任务要求给 file:line 证据）。

## 1. 判定：是转移所有权，不是委托/加签

| 证据 | file:line | 说明 |
|---|---|---|
| 路由 | `processplatform_service_processing/src/routes.rs:61` `POST /task/{id}/transfer/{person}` | 前端 `approvalTaskService.transferTask` 打的就是它 |
| handler | `processplatform_service_processing/src/lib.rs:4516` `task_transfer` | 会话门 → 事务 → `SELECT ... FOR UPDATE` |
| 写库 | `lib.rs:4575` `UPDATE x_task SET person = $1 WHERE id = $2` | **改的是任务的办理人列本身**：没有新增 task 行、没有写 `x_workcompleted`、没有加签人字段 |
| 审计 | `lib.rs:4590` `INSERT INTO x_record (..., record_type 'transfer', content {action:assign, fromPerson, toPerson, operator}, creator=真实操作人)` | 历史**只增不删**（x_record 追加） |

若是「委托/加签」，通常会保留原 task 的 person 并另插一行/加一列代理关系；这里是把唯一办理人改掉。

## 2. 可见性：原人不可见、新人可见

| 面 | file:line | 判据 |
|---|---|---|
| 待办列表 | `processplatform_assemble_surface/src/task.rs:321`（分页核心）与 `:334` | `AND t.person = $3` / `AND t.person = $1`：列表只出本人任务，转办后原人查不到、新人查到 |
| 任务详情 | `processplatform_service_processing/src/lib.rs:1973` `task_id` → `u4_require_actors(U4ActorKey::Task, id)` | 授权列见 `lib.rs:803-806`：`x_task.person` 或 `x_work.creator`；原办理人既不是新 person、也不是发起人 → **403**；新人命中 person → 200 |
| 越权 | 同上 | 既非 person、非 work_creator、非 admin 的陌生会话 → `AppError::Forbidden` |

注意：若原办理人**恰好也是发起人**（x_work.creator），按既有口径他仍能看详情——这是既有的「流程双方」授权规则，不是转办遗留，本轮没有新造规则去覆盖它。

## 3. 前端语义与文案

- `frontend/apps/desktop/src/views/ApprovalTaskDetail.vue:107` 按钮「指派/转办」；
- `:378-380` `canAssign = actionable || isAdminRole || me === initiator`（与后端授权面一致）；
- `:390-392` 确认文案「…指派/转办给 X…这会改变当前处理人。」；
- `:440` 成功提示「已指派/转办给 X」；
- `frontend/packages/apis/src/domainFacades.ts` 的 `transferTask` 注释写明后端真实实现与状态守卫。

全文没有「委托 / 加签 / 协办 / 代理」字样 ⇒ 无需校正文案。

## 4. 残留与限制（如实）

- **legacy 镜像表 `PP_C_TASK` 不随本转办更新**：转办只写 `x_task`。若某个兼容端点仍按 `PP_C_TASK` 列待办，原办理人在那条老路径上仍可能看到该任务。canonical 待办口径（前端实际使用的）是 `x_task`，故本轮不扩面改它（那会是新规则）。
- **work 级读端点**（如 `work_id_processing`）的授权是另一条线，不在本判定范围。
- 未在浏览器里实点转办；判定基于源码与既有测试。
- 未加新测试：任务要求「已符合则给证据、不改代码」，且现有 `processplatform_service_processing` 全量测试全绿。

## 5. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 test -p processplatform_service_processing`（一次性 PG 55464，已删除） | 0（lib 273 passed / 23 ignored；集成 1/1/1 passed） |
| `cargo +1.100.1 test -p processplatform_service_processing`（无库） | 8 failed（`t210_null_row_tests`、维护批次等全是要真库的用例：连接被拒）——环境原因，带库后 0 |
| `cargo +1.100.1 check -p processplatform_assemble_surface --all-targets` | 0（该 crate 含 printpdf，Windows GNU 无法链接测试，故只做 check） |
| `cargo +1.100.1 fmt --check` | 0 |
| `cd oa4rust && pnpm typecheck` | 0 |
| `cd oa4rust && pnpm test` | 0（357 files / 2659 tests passed） |
| `node scripts/check-docs-integrity.mjs` | 0 |
