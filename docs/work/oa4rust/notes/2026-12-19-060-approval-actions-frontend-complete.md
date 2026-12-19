# 审批动作面前端补齐复核：退回/撤回/终止/转办（t540）

- 日期：2026-12-19
- 结论：**四个动作 + 催办都已接在语义正确的页面，没有缺失按钮 → 零代码改动**（本 note 之外未写仓库）。
- 背景：任务来源的对标报告写于更早状态（「详情只有通过/驳回、我发起的只有催办」）；此后 t415（终止）、t418（转办）、t474（退回真实实现 + 按钮）已陆续落地。

## 1. 动作 × 适用对象 × 前端入口 × 后端端点

| 动作 | 适用对象 | 前端入口（file:line） | 后端端点 → handler | 权限（服务端） | 前置状态 | 入参 / 出参 |
|---|---|---|---|---|---|---|
| 审批通过 / 驳回 | **待办**（办理人） | `ApprovalTaskDetail.vue:98-99`（`submit('reject'|'approve')`） | `POST /task/{id}/complete`、`/task/{id}/reject` → `task_complete` / `task_reject` | `u4_require_actor(x_task.person)` 或 admin | task `active/processing` | body `{opinion, data?}`；ActionResult |
| 指派 / 转办 | **待办**（当前办理人 / 发起人 / 上游 / admin） | `ApprovalTaskDetail.vue:107`（面板 + 二次确认，t418） | `POST /task/{id}/transfer/{person}` → `task_transfer`（lib.rs:4398+） | admin ∪ 当前 person ∪ `x_work.creator` ∪ 上游已办人 | task `active/pending/processing` | 路径参数 id、person；返回 `{id,fromPerson,toPerson,person,newPerson}` |
| 退回 | **待办**（当前审批人） | `ApprovalTaskDetail.vue`（「退回」面板：必填原因 + 二次确认，t474） | `PUT /work/v2/{id}/rollback`，body `{reason}` → `work_v2_id_rollback_core`（lib.rs:1212+） | admin ∪ 当前审批任务 person | work 非终态；存在审批中任务 | 返回 `{id,returned,newTaskId,toActivity,…}` |
| 撤回 | **我发起的**（发起人） | `StartedWorkView.vue:38`（确认框，handler `:149`） | `POST /work/v3/retract`，body `{retractTaskList}` → `work_u2_v3_retract` | 会话 + 持有该 job 已办 | 任务存在且同 job | 返回 `{retracted,job}` |
| 终止 | **我发起的**（发起人 / admin） | `StartedWorkView.vue:39`（确认框「终止后不可恢复」，`:161-192`） | `POST /work/{id}/terminate` → `work_v2_id_terminate`（lib.rs:892） | admin ∪ `x_work.creator` | work 非终态（`work_actions` 状态机） | 返回 work JSON |
| 催办 | **我发起的** | `StartedWorkView.vue:37`（handler `:213`） | `GET /task/{id}/urge` → `task_id_urge`（lib.rs:1640） | `u4_require_actors(Task)`（person/发起人/admin） | 任务非终态（终态 400 中文原因） | 无 body；x_record 留痕 |
| 抄送 | **我发起的** | `StartedWorkView.vue:41`（抽屉） | `POST .../read/work/{workId}` | 归属门 | — | 写待阅记录 |

## 2. 为什么不新增按钮

- **待办侧**已覆盖「办理/转手/退回」；撤回与终止在语义上属发起人侧（后端也确实按 `x_work.creator` 鉴权），放到办理人详情页对普通办理人只会是 403，正是任务要求 3「不要提升权限」要避免的误导性按钮。
- **我发起的**已覆盖「催办/撤回/终止/抄送」。
- 按钮可见性只是提示，最终由服务端 `u4_*` 门裁定（前端不做权限判定）。

## 3. 测试

没有新增行为 → 没有可写红的断言（「旧代码无按钮必红」不适用：旧代码已经有按钮）。既有契约测试复跑：

```
pnpm exec vitest run apps/desktop/src/views/ApprovalTaskDetail apps/desktop/src/views/StartedWorkView
Test Files  6 passed (6)
Tests  22 passed (22)
```

覆盖：动作栏恰好两个审批按钮、转办面板接线、退回面板接线、撤回按钮与端点、终止确认。

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| `pnpm typecheck` | 0 |
| 定向 vitest（上） | 0（22 passed） |
| `pnpm exec vitest run`（全量） | 0（357 files / 2664 tests） |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git add/commit/push。
