# 审批「退回 / 指派」语义现状取证与拍板选项（t439）

- 日期：2026-12-19
- 性质：**只读**（不改产品代码/测试）。行号以当前字节为准，会漂移，引用时以符号名为锚。
- 与既有记录的关系：`2026-12-19-026-approval-actions-return-transfer.md`（退回/转办契约提案）与
  `2026-12-19-028-approval-actions-decision-memo.md`（决策备忘）已经覆盖过一轮。本文件按**当前字节复核**，
  只写它们之后发生变化或需要用户拍板的部分；`028` 的三处已过期读数见 §6。

## 0. 一屏结论（给 5 分钟决策）

1. **转办**（把任务换个人）后端真实、前端已接；**指派**（指定岗位/多人/带理由）后端只有只读 stub。
2. **「退回」目前没有可用的产品语义**：`goback` 只把整单打回 pending，`rollback` 只写一条记录、不回滚状态，
   `reroute` 没有目标人、只会把单子打成 rerouted 并取消任务。
3. 需要你拍的是：**先补前端入口（便宜但语义勉强）**、**新做真正的退回语义（贵但正确）**、
   还是**先把转办扩成指派（另一条产品线）**。三者互斥，见 §7。

## 1. 端点取证矩阵（动作 → 后端 → 前端 → 权限 → 缺口）

| 动作 | 路由（当前字节） | handler / 行为 | 权限 | 前端入口 | 缺口 |
|---|---|---|---|---|---|
| 撤回（work 级） | `POST /work/{id}/retract`（processing `routes.rs:53`） | `work_v2_id_retract`（`lib.rs:946-998`）：会话门 → `FOR UPDATE` 锁 x_work → `u4_require_actor(x_work.creator)` → `validate_work_action(Retract)`（`:972-975`，t431）→ 事务里 `x_work=retracted` + 该 work 全部 `x_task=cancelled`（`:976-987`）。**无 x_record、无通知** | 发起人本人或 admin | 无（StartedWorkView 的「撤回」走的是 v3 任务级） | 前端没用它 |
| 撤回（v3 任务级） | `POST /processplatform/service/processing/work/v3/retract`（`routes.rs:225`） | `u2::work_v3_retract_body` → `work_v3_retract`（`lib.rs:1239-1259`）：按已办持有关系删下游 task、刷 work 时间，返回 `{retracted, job}` | 会话 + 已办持有（IDOR 门） | StartedWorkView「撤回」（`:38`，实现 `:132-151`） | 无 |
| 终止 | `POST /work/{id}/terminate`（`routes.rs:52`） | `work_v2_id_terminate`（`lib.rs:892-943`）：会话 → 锁行 → `u4_require_actor(creator)` → `validate_work_action(Terminate)` → `x_work=terminated` + `end_time` + `x_record(terminate, creator=会话人)` | 发起人或 admin；终态拒绝 | StartedWorkView「终止」（`:39`，实现 `:171-194`） | 无 |
| 转办 | `POST /task/{id}/transfer/{person}`（`routes.rs:61`） | `task_transfer`（`lib.rs:4398-4453`）：会话 → 锁 task → `u4_require_actor(x_task.person)` → 状态必须 active/pending/processing → `UPDATE x_task SET person=$new` → `x_record(transfer, "from A to B", creator=会话人)` | 任务办理人或 admin | ApprovalTaskDetail「转办」（`:102-120`，实现 `:329+`，t418） | 无（通知见 §5） |
| 指派 assignment | `GET /processplatform/assemble/surface/work/{id}/assignment/manage`（surface `routes.rs:1131`；另有 `:664/:721/:1169` 别名） | `work_id_assignment_manage`（surface `work.rs:1354-1374`）：只 `SELECT xid,xcreateTime,xupdateTime FROM PP_C_WORK`。**无目标人参数、无写库** | 无（只读 stub） | 无 | **后端无实现 + 前端无入口** |
| 退回 goback | `POST /processplatform/service/processing/v2/goback/{work}/{id}`（`routes.rs:125`）、`POST .../work/v2/{id}/goback`（`:219`） | `work_v2_id_goback_p2`（`lib.rs:1062-1069`）→ core（`:1000-1048`）：会话 → 锁 x_work → `u4_require_actor(x_work.creator)` → **无状态机** → `x_work=pending`、`x_task(active)=pending`、`x_record(goback, creator=system)` | 发起人或 admin | 无 | 语义是「整单打回起点」，不是「退回上一步」；不选目标节点、不恢复表单数据 |
| 退回 rollback | `PUT /work/v2/{id}/rollback`（surface `routes.rs:1146-1147`；GET 别名 `:703-704`） | `work_v2_id_rollback`（`lib.rs:1109-1117`）→ core（`:1071-1106`）：`u4_require_work_owner` → 读最近 `x_snap` → 写 `x_record(rollback, content=snap_data, creator=system)` → 返回快照。**不 UPDATE x_work/x_task、不恢复 x_data、无状态机** | 发起人或 admin | 无 | 不是回滚，只是「把快照写进记录」 |
| 改派 reroute | `PUT /work/v2/{id}/reroute`（surface `routes.rs:1142-1143`） | `work_v2_id_reroute`（`lib.rs:1219-1237`）→ core（`:1188-1216`）：owner 门 → `x_work=rerouted`、非 cancelled 任务全 cancelled。**没有目标人参数** | 发起人或 admin | 无 | 不是「指派」，是「作废并重来」 |
| 催办 | `GET /task/{id}/urge`（`routes.rs:187`；别名 `:107`） | `task_id_urge`（`lib.rs:1522-1579`）：会话 → `u4_require_actors(Task)` → 终态 400 → `x_record(urge, creator=会话人)`；不改任务状态、无去重 | 任务办理人 / 发起人 / admin | StartedWorkView「催办」（`:37`，实现 `:195-213`） | 无 |

> 补充：`task_id_replace`（`lib.rs:1582-1638`）是另一套「转办」：旧 task 置 `replaced`、新插一条 `pending` 任务，**不写 x_record**。它目前没有 surface 路由（§1 的转办走 `task_transfer`）。

## 2. 数据模型（与「指派」相关的列 / 历史表）

| 对象 | 内容 | 证据 |
|---|---|---|
| `x_task` | `id/title/work/activity/activity_token/**person**/start_time/end_time/task_status/create_time/deleted_at` —— **person 是唯一办理人列**，没有 candidate（候选）、没有 delegation（委托）列 | `oa4rust/backend/migrations/020_create_processplatform_tables.sql:17-29` |
| `x_work` | `creator/work_status/start_time/end_time` | 同上 `:4-15` |
| `x_record` | `work_id/task_id/record_type/content/creator/create_time` —— 转办/终止/催办/退回/回滚的**唯一历史**（没有独立的 transfer 历史表） | 同上 `:49-57` |
| `x_snap` | rollback 的输入（快照 JSONB） | 同上 `:41-47` |
| `x_empower` | `from_person/to_person/role_id/enabled`，注释写「role delegation」 | `migrations/016_create_x_empower.sql:1-14` |

⚠️ **委托目前不生效**：`x_empower` 只有 `empower` crate 的 CRUD（`backend/crates/empower/src/lib.rs:113,185,201,...`），
`shared_http` 的 `require_owner` / `is_admin`（`shared_http/src/middleware/rbac.rs:558-570`、`:76+`）**不读它**。
也就是说「授权委托」记了，但被委托人不会因此获得权限。

## 3. 权限模型

- 所有动作都要会话（`u4_session`，`lib.rs:440-444`；无会话 401）。
- **work 级**（撤回/终止/goback/rollback/reroute）：`u4_require_actor(x_work.creator)` 或
  `u4_require_work_owner` ⇒ 发起人本人或 admin；`creator` 为空时仅 admin（`lib.rs:446-493`）。
- **task 级**（转办/催办）：`u4_require_actors(U4ActorKey::Task)` ⇒ `x_task.person` 或 admin
  （`lib.rs:795+`、`:827+`）。
- `requires_admin` 前缀**不覆盖**这些路径（它们不是 `/admin/*`）：写方法由 `PermissionRegistry` +
  handler 内归属门双重约束；GET 别名的变更动作（surface 的 GET retract/rollback/terminate、urge）
  不受 `requires_admin` 管，只靠 handler 内门。这与 round3 第 9 项「requires_admin 只匹配
  POST/PUT/DELETE」是同一族。
- 指派：stub，没有权限语义。

## 4. 前端入口对照

| 视图 / 动作 | 已接 | 未接 |
|---|---|---|
| `ApprovalTaskDetail.vue` | 通过 (`:98`)、驳回 (`:99`)、转办 (`:102-120`) | 撤回、终止、退回、回滚、指派 |
| `StartedWorkView.vue` | 催办 (`:37`)、撤回 v3 (`:38`)、终止 (`:39`)、抄送 (`:41`) | work 级撤回、退回、回滚 |

`ApprovalTaskDetail.actions.contract.test.ts:35` 明确钉住「action-bar 恰好两个按钮，不引入
retract/rollback/terminate」；`StartedWorkView.vue:119-121` 注释写「v2 的 retract/rollback/terminate 是空壳，
不给它们做按钮」。**这两处的前提已在 t413 之后过期**：surface 的 v2 三个动作现在委托给 processing 的真实实现
（`work_v2_id_retract/rollback/terminate` 的 `t413` 注释，`lib.rs:1101`、`:1150`、`:1198`），
而 StartedWorkView 自己已经在用 processing 的 terminate/retract。

## 5. 事件 / 通知

- 撤回/终止/转办/退回/回滚/催办**都只写 `x_record`**，不发站内信、不发事件；转办不会通知新办理人，催办也不会通知被催办人（只是留痕）。
- `approval_automation.rs` 有一套规则引擎（`plan_actions` `:145`、`AUTOMATION_RULES` `:40`、开关端点
  processing `routes.rs:64-65`），但**全仓没有产品调用点**（只有它自己的测试 `:345`）⇒ 目前自动化不会因任务完成而实际触发。

## 6. 对 028 决策备忘的订正（按当前字节）

1. 028 写撤回「无显式状态机」——现在有 `validate_work_action(Retract)`（`lib.rs:972-975`，t431）。
2. 028 写转办 `x_record` 的 `creator='system'`——现在是会话人 `session.person_unique`（`lib.rs:4442`）。
3. 028 把 assignment 归到 processing `lib.rs:1400-1420`——实际 handler 在 surface `work.rs:1354-1374`，只读。
4. 028 说 `POST /work/{id}/retract` 是前端「撤回」的来源之一——前端实际走 v3 任务级（`routes.rs:225`）。

## 7. 拍板选项（互斥，选一个方向）

### 选项 A：复用现有语义，只补前端入口（最便宜）
- **内容**：在详情/我发起页给 `goback`（整单打回）或 `rollback`（写快照记录）加按钮，沿用现有端点。
- **影响面**：前端 2 个视图 + 契约测试；后端不改。
- **工作量**：S（0.5–1 天）。
- **风险**：**中高**。`goback` 会把整单打回 pending、把所有 active 任务置 pending，但没有目标节点、没有表单数据恢复；`rollback` 根本不改状态。UI 上叫「退回」会让用户以为退回到了上一步。
- **不可逆点**：`goback` 的 `x_work.status=pending` 与 `x_task.status=pending`（数据库写入）；恢复只能靠再操作。
- **建议**：如果只做 A，按钮必须叫「打回重办（整单）」而不是「退回」，且必须先补一个明确的二次确认文案。

### 选项 B：新做真正的「退回」语义（推荐方向，但最贵）
- **内容**：新增 `POST /task/{id}/return`（或 work 级）：显式 `targetActivityId`（或由 `x_snap`/`x_process_transition` 推导）、退回后任务归属（原办理人/发起人/重新分派）、是否恢复 `x_data`、`x_task.task_status` 新值。
- **影响面**：processing 状态机 + 事务 + `x_record` 新类型 + 前端（目标选择、确认、错误回显）+ 带库测试；迁移一般不需要（复用表）。
- **工作量**：M/L（后端 2–4 天 + 前端 1 天，028 的估算）。
- **风险**：高（状态机与数据恢复最容易做错；一旦写坏 `x_task`，待办谓词与统计都会歪）。
- **不可逆点**：写 `x_work/x_task/x_data/x_record`。
- **前置拍板**：目标节点怎么定、归谁、是否恢复表单、新状态名。

### 选项 C：先把「转办」扩成「指派」（另一条产品线）
- **内容**：`task_transfer` 已能换人；扩展为目标可以是人/岗位、带理由、保留原办理人可见、写 `x_record` 与通知。
- **影响面**：processing 一个 handler + 前端选择器；不需要动退回状态机。
- **工作量**：M（后端 1–2 天 + 前端 1 天）。
- **风险**：中（权限、通知、可见性）。
- **不可逆点**：`x_task.person` 变更 + `x_record`。
- **适用**：如果用户的真实痛点是「单子卡在某人手里，换人处理」，C 比 B 小且不碰退回语义。

### 基线（什么都不做）
- 现状没有错误的假交互；但「退回/指派」两个词在产品上都没有真实语义，用户如果点了现有按钮（goback/rollback）会被误导。

## 8. 证据采集命令（可复现）

```
# 路由与 handler
Select-String -Path oa4rust/backend/crates/processplatform_service_processing/src/routes.rs -Pattern "retract|terminate|transfer|goback|urge"
Select-String -Path oa4rust/backend/crates/processplatform_service_processing/src/lib.rs -Pattern "pub async fn (work_v2_id_retract|work_v2_id_terminate|work_v2_id_rollback|work_v2_id_goback|task_transfer|task_id_urge)"
# 表结构
Select-String -Path oa4rust/backend/migrations/020_create_processplatform_tables.sql -Pattern "CREATE TABLE"
# 前端入口
Select-String -Path oa4rust/frontend/apps/desktop/src/views/ApprovalTaskDetail.vue -Pattern "action-bar|转办|submit\("
Select-String -Path oa4rust/frontend/apps/desktop/src/views/StartedWorkView.vue -Pattern "撤回|终止|催办|@click"
```

## 9. 门禁与边界

- `node scripts/check-docs-integrity.mjs` → EXIT=0（结果见任务回执）。
- 只读：没有改任何产品代码或测试；唯一产物是本文件。
- 未碰 `.local.keys`；未 git add/commit/push。
