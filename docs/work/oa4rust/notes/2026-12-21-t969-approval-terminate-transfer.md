# 审批动作面：终止/转办 前端闭环取证（t968）

- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 结论：**两项前端入口都已存在**，本单零代码改动（与 t965 同型）。

## 1. 取证

### 终止（发起人，StartedWorkView.vue）
- 按钮：`:39` `<button ... o2-btn--danger ... :aria-label="'终止 ' + readableStartedTitle(...)" :disabled="isWorkTerminal(w) || terminateBusy" @click="askTerminate(w)">`
- 状态提示：`:47` `data-testid="started-work-terminate-status"`
- 二次确认：`:70` `<ConfirmDialog :open="terminateOpen" title="确认终止" :message="terminateMessage" confirm-text="确认终止" tone="danger" :busy="terminateBusy" @confirm="doTerminate" ...>`
- 状态与文案：`:160-164`（`terminateOpen/pendingTerminateWork/terminateStatus/terminateBusy/terminateMessage`）
- 调用：`doTerminate` → `approvalTaskService.terminateWork(id)`（本文件 `:186` 附近）；成功 `invalidateQueries`，失败 `describeFailure('终止失败', error)`。
- 终态只读口径：`:165` 注释（与后端 work_actions 同口径，真门在服务端）。

### 转办/指派（办理人，ApprovalTaskDetail.vue）
- 可见性：`:108` `v-if="canAssign"`（角色面 = 当前办理人 / 发起人 / 上游办理人 / admin，见 `:374-375` 注释）。
- 按钮：`:112`「指派/转办」
- 面板：`:113` `data-testid="task-transfer"`；目标人从人员目录选：`:114-117`（`#transfer-person` + `OrganizationSelector`，`:116-117`）
- 提交按钮：`:126-127`（`!transferPerson.trim()` 时禁用，`@click="askTransfer"`）
- 成功提示：`:131` `transferNotice`
- 二次确认：`:135-141`（标题「确认指派/转办」，`@confirm="submitTransfer"`）
- 调用：`submitTransfer` → `approvalTaskService.transferTask(taskId.value, person)`（`:440`）；失败走 actionError 原文。

### 后端契约（未改）
- 终止：`POST /work/{id}/terminate`（processing `work_v2_id_terminate`：会话门 + 归属门 + 状态机 + 同事务写 x_work/x_record）。surface 的 `/work/v2/{id}/terminate` 是空壳（`StartedWorkView.vue:157-159` 注释已写明不用它）。
- 转办：`POST /task/{id}/transfer/{person}`（`task_transfer`）。

## 2. 与任务要求的差异（只记不改）

任务要求「终止」带**必填原因**。但当前后端 `/work/{id}/terminate` 只接 work id，**没有 reason 字段**（x_record 的 content 由服务端生成）。前端因此没有原因输入框。这属「后端缺字段」，按纪律只记在本 note，不改后端契约。

## 3. 测试（实跑）

```
pnpm exec vitest run ApprovalTaskDetail.transfer.contract.test.ts   ApprovalTaskDetail.assign.behavior.test.ts   StartedWorkView.terminate.contract.test.ts
Test Files  3 passed (3)
     Tests  15 passed (15)
```

## 4. 注入反证

本轮没有新增断言（零改动），因此没有注入对象；既有测试已覆盖调用参数与失败分支。若要补注入，可在 `transferTask(taskId, person)` 的 person 实参或 `terminateWork(id)` 的 id 上做。

## 5. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（上述三文件） | 0（15 passed） |
| desktop type-check / type-check:test | SKIP（零代码改动，如实标注） |
| `node scripts/check-docs-integrity.mjs` | 0 |
