# ApprovalTaskDetail.actions：源码断言 → 真挂载行为断言（t717）

- 来源：note 088 / note 110 推荐的 P0 族 `apps/desktop/src/views/ApprovalTaskDetail.actions.contract.test.ts`（表格记 6 条，文件实际 3 个 `it`）。
- 真实对象：`ApprovalTaskDetail.vue` 的动作区（approve/reject）。
- Harness：`createApp` + `mount`（jsdom），mock `vue-router`、`@tanstack/vue-query`、`@oa4rust/sdk`（记录 `H.calls`）、`@oa4rust/sdk/vue`；`router-link` 用 `defineComponent` 风格 stub。
- 同文件改写（沿用 t713 先例），不新增文件。

## 断言映射

| 旧断言 | 新行为断言 |
| --- | --- |
| it1 `@click="submit('reject')"` / `submit('approve')` / `approveTask(taskId.value, payload)` / `rejectTask(...)` 文本 | 真点击「审批通过」→ `POST /task/task-1/complete {opinion:''}`；真点击「驳回」→ `POST /task/task-1/reject {opinion:''}` |
| it2 `action-bar` 恰好两个 `<button>`，且不含 `submit('retract'/'rollback'/'terminate')` | DOM：`.action-bar button` 文本序列恰为 `['驳回','审批通过']`，且不含「撤回/退回/终止」 |
| it3 `actionError.value = describeFailure('提交失败', error)` 文本 | 让 complete 失败（`权限不足`）→ `[role=alert]` 文本含 `提交失败：权限不足`，且未跳转 |

3 条全部可行为化；无不可行为化断言需要保留。内置 mutate 反证元测试不存在于本文件，反证由外部注入证明承担。

## 注入证明

把驳回按钮的 `@click="submit('reject')"` 改成 `submit('approve')`：
只有 it1 红：`AssertionError: expected [ { verb: 'get', …(1) }, …(7) ] to deep equally contain { verb: 'post', …(2) }`（1 failed | 2 passed）。
还原后 `ApprovalTaskDetail.vue` SHA256 `CEE2F8DA0769ACFF78923BA1DCCD1B077DC01653FDD77CDAD5B3FB7B73BEA90A` 注入前后一致。

## 格式无关证明

只改引号/空白：`@click="submit('reject')"` → `@click='submit(&quot;reject&quot;)'`、`approveTask(taskId.value, payload)` → `approveTask( taskId.value ,  payload )`、`describeFailure('提交失败', error)` → `describeFailure( '提交失败' ,  error )`：
- 旧 needle（临时用 HEAD 版契约文件，跑完即删）：2 failed | 1 passed；
- 新行为断言：3 passed。
还原后 SHA256 仍为 `CEE2F8DA…EA90A`。

## 门禁

- 定向：`pnpm exec vitest run src/views/ApprovalTaskDetail.actions.contract.test.ts` → 3 passed。
- `pnpm typecheck` → EXIT 0。
- `node scripts/check-docs-integrity.mjs` → 失效 0，EXIT 0。
- 未跑全量（按任务要求省时间）。

## 改动文件

- `oa4rust/frontend/apps/desktop/src/views/ApprovalTaskDetail.actions.contract.test.ts`（同文件改写为行为断言）
- `docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md`（只改该族一行，标 t717）
- 本 note
