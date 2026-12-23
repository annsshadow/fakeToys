# t492：verify submit 跨局响应竞态（t483-3）

## 1. 问题

验真页（`laiyipao/miniapp/src/subPackages/extra/pages/verify/verify.vue`）的 `submit()` 没有请求序号，与 `fetchReplay()` 也不互斥：

- A 局的 `verifyReplay` 在途时，玩家改 battle_id 到 B 局并重新「取复现信息」；
- A 局的旧响应后到，仍会写 `result`（B 局页面出现 A 局的裁定卡）并写入「本次验真记录」；
- 失败响应同样会把 A 局的错误提示盖到 B 局。

## 2. 依据

- `verify.vue:489-511`（改前）`submit()`：`await api.verifyReplay(id, hash)` 后无条件 `result.value = verified` 并写 `verifyHistory`。
- `verify.vue:464-487`（改前）`fetchReplay()`：入口清 `replayInfo` / `outcome` / `result`，但不作废在途提交。
- `verify.vue:270-274`：onLoad 设置 `battleId` 后 `void fetchReplay()`；`verify.vue:307-309` `refillBattleId()` 只改 `battleId`。
- `verify.vue:503-506`：G125 记录按 `(id, matched, at)` 写入，旧局响应会污染本次记录。

## 3. 改动

- `verify.vue`：新增模块级 `let submitSeq = 0`。
  - `fetchReplay()` 入口 `submitSeq++`：切局 / 重取复现信息即作废在途提交。
  - `submit()` 在 battle_id 校验后 `const seq = ++submitSeq`。
  - 成功回写与 catch 回写前都校验 `seq !== submitSeq || Number(battleId.value) !== id` → 直接 return，不写 `result` / `errMsg` / `verifyHistory`。
- 新增 `verify_t492_submit_race.test.ts`：A 局提交挂起 → 切 B 局取复现信息 → 释放 A 响应，断言无 `#r17-authority-card` 且 `verifyHistory` 不含 A 局记录。

## 4. 验证

- RED（改前源码）：定向跑 `verify_t492_submit_race.test.ts` → **1 failed (1)**，`#r17-authority-card` 断言 `expected true to be false`。
- GREEN（改后）：verify 目录 **6 文件 / 25 用例通过**（含 R285、T489、t491 既有用例不回归）。
- 门禁：`pnpm type-check`、`pnpm run lint`、`pnpm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）通过。
- 全量：`pnpm test` → **327 文件通过 | 1 跳过（328）；2902 用例通过 | 2 跳过（2904）**。

## 5. 遗留风险

- `fetchReplay()` 自身的回写仍未校验 battle_id：`getReplay` 在途时切局，旧响应仍可能写入 `replayInfo`（`fetching` 守卫会挡住第二次取信息，但不会丢弃旧响应）。与 t483 同族，不在本任务范围，建议后续单列任务修复。
- 未做真机走查；竞态以 jsdom + 挂起 Promise 的组件测试验证。
