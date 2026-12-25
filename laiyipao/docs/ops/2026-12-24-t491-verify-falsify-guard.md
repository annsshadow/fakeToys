# t491：verify doFalsify 旧结论清理与并发互斥（t483-2）

## 1. 问题

验真页（`laiyipao/miniapp/src/subPackages/extra/pages/verify/verify.vue`）的「提交伪造哈希」入口有两个缺陷：

1. `doFalsify()` 只清 `outcome`，不清 `result` / `errMsg`：上一次验真通过留下的裁定卡（`#r17-authority-card`，含「验真通过」）会与这一次伪造提交失败的错误提示**同时显示**，玩家可能误以为伪造提交也验真通过了。
2. `doFalsify()` 只检查 `falsifying`，不与 `replaying` 互斥：本地重放正在 `await verifyReplay` 在途时点「提交伪造哈希」，会并发发起第二次验真提交（服务端每次都会落一行验真记录，污染本次验真记录与统计口径，与 R285 修 doReplay 的同一类问题）。

## 2. 依据

- `verify.vue:550-563`（改前）：`doFalsify` 仅 `if (falsifying.value) return`，随后只 `outcome.value = null`。
- `verify.vue:489-511` `submit()`：T489 已在入口清 `result` / `errMsg`，但 `doFalsify` 在无复现信息等早退分支不经过 `submit`。
- `verify.vue:513-545` `doReplay()`：R285 已有 `if (replaying.value) return`，`replaying` 覆盖 30ms 延迟窗口与 `submit()` 在途期；`doFalsify` 缺少对应的反向互斥。
- 既有测试：`verify_inflight.test.ts`（R285，只覆盖 doReplay）、`verify.test.ts:252-282`（T489 与伪造哈希流程）。

## 3. 改动

- `verify.vue:550-566` `doFalsify()`：
  - 入口守卫改为 `if (falsifying.value || replaying.value) return`；
  - 通过复现信息检查后，先撤下旧结论：`outcome.value = null`、`result.value = null`、`errMsg.value = ''`，再置 `falsifying` 并 `await submit('0000000000000000')`；
  - `submit()` 内 T489 的按调用序清理保持不变（失败分支 `result = null` + `errMsg`）。
- 新增 `verify_t491_falsify_guard.test.ts`：2 个 RED→GREEN 用例
  1. 验真通过后点伪造哈希且接口失败 → `#r17-authority-card` 与 `.verdict-box` 均不存在、`#verify-battle-err` 显示新错误；
  2. 首次 `verifyReplay` 挂起（重放在途）时点伪造哈希 → `verifyReplay` 仍只调用 1 次，且不出现错误提示。

## 4. 验证

- RED（改前源码）：`pnpm vitest run src/subPackages/extra/pages/verify/verify_t491_falsify_guard.test.ts` → **1 failed | 1 passed (2)**；失败用例为「重放提交在途时点伪造哈希」，`expected "vi.fn()" to be called 1 times, but got 2 times`。
- GREEN（改后）：verify 目录 **5 文件 / 24 用例通过**（含 R285、T489 既有用例不回归）。
- 门禁：`pnpm type-check`、`pnpm run lint`、`pnpm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）通过。
- 全量：`pnpm test` → **326 文件通过 | 1 跳过（327）；2901 用例通过 | 2 跳过（2903）**。

## 5. 遗留风险

- 第一条用例在改前源码也通过：`submit()` 的 T489 清理已经覆盖了「复现信息存在」的主路径，`doFalsify` 的显式清理主要兜住早退/未来分支，属防御性一致性修复。
- 反向互斥（在 `doFalsify` 在途时点重放）未加守卫，不在 t483-2 范围内；`doReplay` 的 `replaying` 守卫不感知 `falsifying`，若后续需要彻底串行化可一并补上。
- 未做真机走查；并发窗口以 jsdom + 挂起 Promise 的组件测试验证。
