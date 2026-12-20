# 2026-12-20 ApprovalTaskDetail.rollback：源码断言 → 真挂载行为断言（t718）

## 来源与范围

- 来源：note 088 / note 110 推荐的 P0 族 `apps/desktop/src/views/ApprovalTaskDetail.rollback.contract.test.ts`（表格记 10 条，文件实际 3 个 `it`）。
- 真实对象：`ApprovalTaskDetail.vue` 的退回区（t474，PUT /work/v2/{id}/rollback）+ 门面 `domainFacades.ts` 的 `rollbackTask`。
- Harness：沿用 t717（同文件同目录 actions 族）的 jsdom 真挂载模板——`createApp`+`mount`，mock `vue-router`/`@tanstack/vue-query`/`@oa4rust/sdk`（记录 `H.calls`）/`@oa4rust/sdk/vue`；`router-link` 用 `defineComponent` 风格 stub；`@oa4rust/ui` 用真实组件（ConfirmDialog 真渲染 `[role=dialog]`）。
- 同文件改写，不新增测试文件。产品代码零改动。

## 断言映射（3 it / 10 条源码断言 → 4 个行为 it）

| 旧源码断言 | 新行为断言 |
|---|---|
| it1 门面 `rollbackTask:(workId,reason)=>` 正则 + `api.put(\`/work/v2/${encodeURIComponent(workId)}/rollback\`, { reason })` + `SRC` 调 `rollbackTask(workId.value, reason)` | 真点击退回全流程（点「退回」→填 textarea→点「提交退回」→点确认框「确认退回」）后断言 `H.calls` 含 `{verb:'put', path:'/processplatform/service/processing/work/v2/work-1/rollback', body:{reason:'信息有误'}}` |
| it2 `v-if="actionable" data-testid="task-rollback"` | DOM：`task_status='active'` 时 `[data-testid=task-rollback]` 存在；`'completed'` 时不存在 |
| it2 `rollbackReason` / `function askRollback` / `if(submitting||!rollbackReason.trim())return` | 填原因前「提交退回」按钮 disabled；填空白仍 disabled；填真值后 enabled；点「提交退回」只弹 `[role=dialog]` 确认框、尚未发 put（二次确认拦截） |
| it2 `<ConfirmDialog @confirm="submitRollback">` | 真点确认框「确认退回」按钮 → 发起 put（并入 it1 全流程） |
| it3 `if(!workId||submitting||!reason)return` | put 在途（deferred）时「提交退回」disabled，重复点击不再发 put（busy 防重） |
| it3 `actionError.value = describeFailure('退回失败', error)` | 让 put reject（`状态已终结，不可退回`）→ `[role=alert]` 文本含 `退回失败：状态已终结，不可退回`，且未跳转 |
| it3 `invalidateQueries(['r5','approval','detail'])` / `router.push(backTarget)` | 放通 put → `H.invalidated` 含 `['r5','approval','detail','task-1']`，`H.pushed` 为 `['/approval/todo']` |

10 条全部可行为化；不可行为化的源码断言：无（门面签名/端点均经真实 put 调用体现）。本文件无内置 mutate 反证元测试（不同于 t715 的 R528），可证伪性由外部注入证明承担。

## 注入证明（外部，SHA 还原一致）

`ApprovalTaskDetail.vue` SHA256 前后均 `CEE2F8DA0769ACFF78923BA1DCCD1B077DC01653FDD77CDAD5B3FB7B73BEA90A`。

| 注入 | 期望 | 实测 |
|---|---|---|
| `rollbackTask(workId.value, reason)` → `rollbackTask(workId.value, '')` | 只红 it1 | it1 FAIL（`expected [get,get,get,put] to contain {verb:put, body:{reason:'信息有误'}}`，实际 body.reason=''），1 failed / 3 passed，EXIT=1 |
| `describeFailure('退回失败', error)` → `describeFailure('回退失败', error)` | 只红 it3 | it3 FAIL（`expected '回退失败：…' to contain '退回失败：…'`），1 failed / 3 passed，EXIT=1 |

两条注入均精确命中单个 it，证明行为断言真实绑定被测行为而非文本巧合。

## 格式无关证明

只改格式不改语义：`rollbackTask(workId.value, reason)` → `rollbackTask( workId.value ,  reason )`（加空白）、`@click="submitRollback"` → 单引号。

- 旧 needle `approvalTaskService.rollbackTask(workId.value, reason)`：改前 True → 改后 False（旧源码文本断言会红）；
- 新行为断言：4 passed / 4，EXIT=0（绿）；
- SHA 还原一致。

## 门禁

| 命令 | 结果 |
|---|---|
| `vitest run .../ApprovalTaskDetail.rollback.contract.test.ts`（改后） | 4 passed (4)，EXIT=0 |
| `pnpm typecheck`（7 workspace） | EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | 失效 0，EXIT=0 |

未跑全量（按任务要求省时间）。

## 改动文件

- `oa4rust/frontend/apps/desktop/src/views/ApprovalTaskDetail.rollback.contract.test.ts`（同文件改写为行为断言）
- `docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md`（只改该族一行，标 t718）
- 本 note。

产品代码零改动；未 git add/commit/push，未碰 `.local.keys`。
