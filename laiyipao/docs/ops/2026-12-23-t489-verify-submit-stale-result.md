# t489：verify submit 失败残留旧裁定结果（t482-2）

## 1. 问题

验真页 `submit()` 失败时只写 `errMsg`，不清空上一次成功写入的 `result.value`，导致页面同时出现 `#r17-authority-card`「验真通过/已落库」与 `role=alert` 错误；玩家会把旧裁定误认为本次提交结论。按 t482-2 要求，提交开头清 `result.value` 且校验 `battle_id` 为正整数。

## 2. 依据

- `laiyipao/miniapp/src/subPackages/extra/pages/verify/verify.vue:489-502`（改前）：`const id = Number(battleId.value)` 后直接 `result.value = await api.verifyReplay(id, hash)`，catch 仅 `errMsg.value = (e as Error).message`；`:184` `<view v-if="result" id="r17-authority-card">`、`:78` `v-if="errMsg"` `#verify-battle-err` 可同时渲染。
- `laiyipao/miniapp/src/subPackages/extra/pages/verify/verify.vue:464-483`：`fetchReplay()` 已有 `errMsg=''`/`result=null` 与非法 id 提示「请输入有效的 battle_id」，可复用同口径；`:541-554` `doFalsify()` 只清 `outcome`，失败时同样走 `submit()`。
- `laiyipao/miniapp/src/subPackages/extra/pages/verify/verify.test.ts:241-250`：原有用例仅断言失败后 `errMsg` 文本，未先制造 `result` 再失败，因此漏检旧裁定残留。

## 3. 改动

- `laiyipao/miniapp/src/subPackages/extra/pages/verify/verify.vue`：`submit()` 入口置 `result.value = null`、`errMsg.value = ''`，并在 `!Number.isInteger(id) || id < 1` 时提示「请输入有效的 battle_id」直接返回；成功分支用局部 `verified` 接收后再赋 `result.value`，catch 中显式再清 `result.value = null`。
- `laiyipao/miniapp/src/subPackages/extra/pages/verify/verify.test.ts`：新增 t489 用例——先本地重放并提交成功使 `#r17-authority-card` 出现，再让 `verifyReplay` 对伪造哈希 reject 一次，断言 `#r17-authority-card` 消失且 `#verify-battle-err` 显示「验真接口超时」。

## 4. 验证

- RED（改前）：`pnpm vitest run src/subPackages/extra/pages/verify/verify.test.ts` → **1 failed | 15 passed (16)**，`AssertionError: expected true to be false`（verify.test.ts:264，`#r17-authority-card` 仍存在）。
- GREEN（改后）：同命令 **16 passed (16)**。
- 门禁：`pnpm type-check`、`pnpm run lint`、`pnpm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）通过。
- 全量：`pnpm test` → **324 文件通过 | 1 跳过（325）；2897 用例通过 | 2 跳过（2899）**。
- 分组提交：`5f117cb5f`（test）、`6edbaa1eb`（fix），均仅含 laiyipao/ 路径；工作树中 mail.vue 的并行改动属于其他任务，未触碰、未提交。

## 5. 遗留风险

- 本单仅修「失败清旧结论 + 正整数校验」；`submit()` 无请求序号、`doFalsify` 与 `doReplay` 无互锁、切 `battle_id` 后旧响应覆盖新局结论的并发竞态仍存在（已作为 t483 候选 3 报 captain，未在本单扩大范围）。
- 未做真机视觉走查；验证以 jsdom 组件测试与静态门禁为准。
