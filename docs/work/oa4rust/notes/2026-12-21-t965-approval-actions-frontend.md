# 审批动作面前端闭环（退回/撤回）：取证结论（t965）

- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 结论：**前端闭环已经存在**，本单无需改代码（零改动）。与 t762 的结论一致。

## 1. 取证

### 退回（待办详情）
- 按钮：`oa4rust/frontend/apps/desktop/src/views/ApprovalTaskDetail.vue:145`（只在可办理态 `v-if="actionable"`）。
- 必填原因：`:147-148` 的 `#rollback-reason` textarea，提交按钮 `:152` 在 `!rollbackReason.trim()` 时禁用。
- 二次确认：`:161-168` 的 ConfirmDialog（标题「确认退回」、confirmation message 含标题与原因）。
- 调用封装：`:479` `approvalTaskService.rollbackTask(workId, reason)`；成功后清空原因、关面板、`rollbackNotice = '已退回上一节点'`（`:480-482`）。
- 失败文案：`:488` `actionError.value = describeFailure('退回失败', error)`。

### 撤回（我发起）
- 按钮：`StartedWorkView.vue:38`（`:aria-label="'撤回 ' + …"`）。
- 确认与提交：同文件 `askRetract` / `doRetract` → `approvalTaskService.retractTasks(taskIds)`（`:149`），成功后 `invalidateQueries`，失败 `describeFailure('撤回失败', error)`。

### 后端契约（不改）
- processing 侧是真实实现（`work_v2_id_retract`、rollback 路径）；surface 的 `/work/v2/{id}/retract|rollback|terminate` 是旧兼容壳（见 note 2026-12-19-020）。本单未改。

## 2. 逐条对照任务要求

| 要求 | 现状 |
|---|---|
| 详情页按钮 + 确认弹窗 + 必填 reason | ✅ |
| 调用封装 | ✅ |
| 成功后刷新列表/详情 | ✅（撤回 invalidateQueries；退回写 notice 并刷新详情） |
| 失败显示服务端文案 | ✅（describeFailure 带后端原文） |
| 组件测试：点击 → 调用 API → 参数正确 / 400 文案回显 | ✅ 既有 `ApprovalTaskDetail.rollback.contract.test.ts` 与 `R536.startedWorkStatus.contract.test.ts`（本轮实跑 **8 passed**） |

## 3. 注入反证

本轮没有新增断言，故没有注入对象；既有测试已覆盖调用参数与失败分支（上表）。如要补注入，可在 `rollbackTask(workId, reason)` 的实参上做（改 reason → 断言红）。

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（rollback + R536） | 0（8 passed） |
| desktop type-check / type-check:test | SKIP（零代码改动，如实标注） |
| `node scripts/check-docs-integrity.mjs` | 0 |
