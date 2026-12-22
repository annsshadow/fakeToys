# 026 桌面端「终止」审批动作接线（apis 封装 + StartedWorkView 按钮 + 确认/loading/错误回显）

- 日期：2026-12-19
- 范围：仅 terminate（终止）；rollback / 转办留给后续单
- 任务：Team t415（attempt 2，b77d991b-4978-43e2-bff9-3247eeac9607）

## 背景

后端 `POST /work/{id}/terminate` 已是真实实现（`processplatform_service_processing/src/lib.rs:891`
`work_v2_id_terminate`：会话门 → `u4_require_actor(creator)` → `work_actions` 状态机 → 同事务写
`x_work.work_status=terminated` 与 `x_record`），但前端零接线。t380 曾误判「前端缺闭环」为前端漏接，
t406 纠正为后端空壳；后端就绪后，前端闭环是真实剩余项。

## 端点取证（逐字一致）

- `crates/processplatform_service_processing/src/routes.rs:52`：
  `.route("/work/{id}/terminate", post(work_v2_id_terminate))` —— 唯一真实端点，方法 **POST**。
- 同文件 `:224` 另有 `GET .../work/v2/{id}/terminate`（遗留变体）。
- surface 的 `POST /work/v2/{id}/terminate`（`processplatform_assemble_surface/src/.../work.rs:1216`）
  只 SELECT、无权限门、无状态变更，是**空壳**，不得使用。

## 改动

1. `oa4rust/frontend/packages/apis/src/domainFacades.ts`（approvalTaskService，retractTasks 之后）：

   ```ts
   terminateWork: (workId: string) =>
     guardEnvelope(api.post(`/work/${encodeURIComponent(workId)}/terminate`)),
   ```

2. `oa4rust/frontend/apps/desktop/src/views/StartedWorkView.vue`：
   - 发起人视角行操作区新增「终止」按钮（`o2-btn o2-btn--danger o2-btn--sm`），
     `:disabled="isWorkTerminal(w) || terminateBusy"`，终态 tooltip「事项已结束，不能终止」。
   - `isWorkTerminal(w)`：`isWorkCompleted(w)` 或 workStatus ∈ {terminated, retracted, cancelled}
     （与后端 `work_actions` 终态同口径）；复用 `isWorkCompleted`。
   - `askTerminate` 守卫：终态直接写状态并 return（与 `askRetract` :123-127 同型），不打开确认框。
   - 二次确认沿用 ConfirmDialog（title「确认终止」、`tone="danger"`、`:busy="terminateBusy"`）。
   - `doTerminate`：busy 去重 → 调 `terminateWork(id)` → `requireSuccess` →
     就地更新行 `workStatus` → invalidate `['r9','approval','started']` 与 `['r14','workbench','todo']`。
     失败经 `describeFailure` 原样透传服务端文案，不静默；成功文案注明「服务端已确认终止」。
   - 状态回显 `<p role="status" data-testid="started-work-terminate-status">`。
   - 权限：按钮可见/可点只是 UX，真门在服务端（creator/admin + 状态机）。

3. 新增 `oa4rust/frontend/apps/desktop/src/views/StartedWorkView.terminate.contract.test.ts`
   （jsdom，挂载真实组件，mock `@oa4rust/sdk` 与 `@tanstack/vue-query`）：
   - ① 未完成行可点；已完成 / 已终止（readonly）行禁用并给出原因；
   - ② 点击 → 确认 → 只发一次 `POST /work/work-1/terminate`；
   - ③ 失败时显示服务端文案且不发第二次；
   - ④ 成功后回显确认、行变终态、刷新我发起列表。

## 反证

- **RED 原文保留**：对旧代码运行新测试 → 4 failed（无「终止」按钮，`TypeError: Cannot read properties of null (reading 'click')`；① 的 disabled 为 undefined）。
- **注入反证**：把 `terminateWork` 端点改成空壳 `/work/v2/${id}/terminate` → 仅用例 ② 精确判红：
  `AssertionError: expected '/work/v2/work-1/terminate' to be '/work/work-1/terminate'`（1 failed | 3 passed）。
- **字节级还原**：`domainFacades.ts` SHA256 注入前后均为
  `5FF140AABE9A8B8C303FBFCF0C47F8B85AE29FAD2A686AEE1E784ACCAD088B7F`。

## 门禁

- `pnpm exec vitest run <定向>`：4 文件 27 tests passed（终止 4 + 撤回 4 + R536 + R617）。
- `pnpm exec vitest run`（全量，oa4rust 根）：348 files / 2631 tests passed。
- `pnpm typecheck`：7 个 workspace 项目全部通过。
- biome 仅查新增/修改文件：新增测试文件 0 条；`StartedWorkView.vue` 与 `domainFacades.ts`
  仅剩既有告警（useTemplate :116/:125/:211/:251/:257/:260、organizeImports、noUnusedImports），
  均在我改动 hunk 之外（`git diff --unified=0` 核对），本单新增代码已无告警，不越界修。

## 未做

- rollback / 转办 / 加签等其余动作（后续单）。
- 未 `git add` / `git commit`（按任务要求先报告 captain）。
