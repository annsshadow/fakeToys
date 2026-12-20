# ApprovalTaskDetail.transfer：源码断言 → 真挂载行为断言（t719）

- 来源：note 088 / note 110 推荐的 P0 族 `apps/desktop/src/views/ApprovalTaskDetail.transfer.contract.test.ts`（表格记 11 条，文件实际 4 个 `it`）。
- 真实对象：`ApprovalTaskDetail.vue` 的指派/转办接线（t418/t441）。
- Harness：`createApp` + `mount`（jsdom）。只 mock 传输层 `@oa4rust/sdk` 的 `api`（门面 `approvalTaskService` / `orgPersonService` 真实执行，所以断言的路径就是生产路径）、`@oa4rust/sdk/vue` 会话、`@tanstack/vue-query`（记录 `invalidateQueries`）、`vue-router`；`RouterLink` 用 `defineComponent` stub。
- 同文件改写（沿用 t713/t717 先例），不新增测试文件。

## 断言映射

| 旧断言 | 新行为断言 |
| --- | --- |
| it1 门面正则 + `transferTask(` 文本 | 真挂载 → 打开面板 → 目录搜索选人 → 提交指派 → 二次确认 → 真实 `POST /task/task-1/transfer/person-target`（路径逐字） |
| it2 `data-testid`、`v-if="transferOpen"`、`submitting`、`!actionable` 文本 | 面板默认不渲染、点击后渲染；在途时连点两次确认只发 1 次；不可办理时点「审批通过」不发请求 |
| it3 `describeFailure('转办失败', …)` + 两条 invalidate 文本 | 转办失败时 `[role=alert]` 含 `转办失败：服务端原文：无权转办`；成功后 `invalidateQueries` 依次收到 r5 detail / r4 todo / r14 workbench，并显示「已指派/转办给 person-target」 |
| it4 `if (…!person) return` 正则 | 未选人时点「提交指派」不弹确认框、不发请求 |

4 条全部可行为化；无不可行为化断言需要保留。本文件无内置 mutate 反证元测试，反证由外部注入证明承担。

## 注入证明

把 `submitTransfer` 的守卫 `if (!taskId.value || submitting.value || !person) return` 改成 `if (!taskId.value || !person) return`（去掉在途防重）：
只有防重复用例红：`AssertionError: expected [ { …(2) }, { …(2) } ] to have a length of 1 but got 2`（1 failed | 4 passed）。
还原后 `ApprovalTaskDetail.vue` SHA256 `CEE2F8DA0769ACFF78923BA1DCCD1B077DC01653FDD77CDAD5B3FB7B73BEA90A` 注入前后一致。

## 格式无关证明

只改引号/空白：`data-testid='task-transfer'`、`v-if=" transferOpen "`、`transferTask( taskId.value ,  person )`、`describeFailure( '转办失败' ,  error )`、`! person`：
- 旧 needle（临时用 HEAD 版契约文件，跑完即删）：3 failed | 1 passed；
- 新行为断言：5 passed。
还原后 SHA256 仍为 `CEE2F8DA…EA90A`。

## 门禁

- 定向：`pnpm exec vitest run src/views/ApprovalTaskDetail.transfer.contract.test.ts` → 5 passed。
- `pnpm typecheck` → EXIT 0。
- `node scripts/check-docs-integrity.mjs` → 失效 0，EXIT 0。
- 未跑全量（按任务要求省时间）。

## 改动文件

- `oa4rust/frontend/apps/desktop/src/views/ApprovalTaskDetail.transfer.contract.test.ts`（同文件改写为行为断言）
- `docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md`（只改该族一行，标 t719）
- 本 note
