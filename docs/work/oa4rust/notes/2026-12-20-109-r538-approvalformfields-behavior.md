# R538 审批表单字段：源码断言 → 行为断言（t713）

- 来源：note 088 的 P1 族。任务标题写 `R538.paymentPasswordChange`，仓库中不存在该文件；按 note 088 行确认真实文件为 `oa4rust/frontend/apps/desktop/src/contracts/R538.approvalFormFields.contract.test.ts`，真实对象 `ApprovalTaskDetail.vue`（`formData` 结构化表单区）。
- 原文件混合：① 是 `formFieldLabel` 纯函数单测；②③④ 已是 jsdom 真挂载；⑤–⑧ 是源码字符串断言（含反证）。

## 断言映射（⑤–⑧ → 行为断言）

| 旧源码断言 | 新行为断言 |
| --- | --- |
| ⑤ saveFormData 回写调用与 `v-model` 逐字保留 | ⑨：改「事由」输入后点「审批通过」→ 断言 `POST /task/task-1/complete {opinion:''}` 且 `PUT /processplatform/service/processing/data/work/work-1 {reason:'改后的事由'}`，并跳转 `/approval/todo` |
| ⑥ 标签必须经 `formFieldLabel(key)` | ②：若直接返回 key，`input[aria-label]` 会是 `reason` 而不是「事由」 |
| ⑦ 空态文案原文 | ④：文案被改则 `toContain(EMPTY_TEXT)` 失败 |
| ⑧ 删掉 saveFormData 调用必须判红 | ⑨：删掉调用则缺 PUT（见注入证明） |

删除的源码机制：`readFileSync`/`resolve` 读取、`normSrc`、`SRC`/`VIEW`、`SAVE_LINE`、`guardLabels`/`guardEmptyState`/`guardSaveFormData`、`identityLabel`/`noEmptyText`/`noSave` 及「R538 变异反证」describe。① 中依赖源码的 `identityLabel === SRC` 一行也删除（其变异意图由 ② 覆盖）。

为让 ⑨ 可断言，sdk mock 的 `api.get/post/put/delete` 记录 `H.calls`，router mock 记录 `H.pushed`（返回行为不变）。

## 格式无关证明

只改格式：`formFieldLabel(key)` → `formFieldLabel( key )`、`{ ...formValues }` → `{  ...formValues  }`、空态文案中间插入 `<!--format-->`（渲染文本不变）：
- 旧断言：①（依赖源码的变异检查）与 ⑤⑥⑦⑧ 失败；
- 运行时 ②③④⑨ 全绿。
还原后 `ApprovalTaskDetail.vue` SHA256 仍为 `CEE2F8DA0769ACFF78923BA1DCCD1B077DC01653FDD77CDAD5B3FB7B73BEA90A`。

## 注入证明

删除 `ApprovalTaskDetail.vue` 提交里的 `await saveChangedFormValues()`：
只有 ⑨ 红：`AssertionError: expected [ { verb: 'get', …(1) }, …(3) ] to deep equally contain { verb: 'put', …(2) }`（1 failed | 4 passed）。
还原后 SHA256 仍为 `CEE2F8DA…EA90A`。

## 门禁

- 定向：`pnpm exec vitest run src/contracts/R538.approvalFormFields.contract.test.ts` → 5 passed。
- `pnpm typecheck` → EXIT 0。
- `node scripts/check-docs-integrity.mjs` → 失效 0，EXIT 0。

## 改动文件

- `oa4rust/frontend/apps/desktop/src/contracts/R538.approvalFormFields.contract.test.ts`
- `docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md`（只改该族一行）
- 本 note
