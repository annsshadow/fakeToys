# t511：verify 取复现信息与重放窗口的旧局竞态（t504-1/2）

## 1. 问题

`laiyipao/miniapp/src/subPackages/extra/pages/verify/verify.vue` 还残留两处「旧局覆盖新局」：

- **t504-1**：`fetchReplay()` 自身的回写没有校验 `battle_id`。A 局的 `getReplay` 在途时切到 B 局并重取，A 局旧响应仍会写进 B 局页面（复现信息卡显示 A 局的 battle_id/种子/哈希）。
- **t504-2**：`doReplay()` 的 30ms 延迟窗口内切局。旧局的本地重放仍会写 `outcome`，并以旧局 hash 向新 `battle_id` 提交 `verifyReplay`。

## 2. 依据

- `verify.vue:473-499`（改前）`fetchReplay()`：`replayInfo.value = await api.getReplay(id)` 无请求序号；入口清空 `replayInfo/outcome/result`，在途时再点会被 `fetching` 挡住，但旧响应仍会回写。
- `verify.vue:527-559`（改前）`doReplay()`：`schedulePending(async () => { ... runReplay(ri) ... submit(r.computedHash) }, 30)`，回调内未复核 `ri`/`battle_id` 是否仍是当前局。
- 对照：`submit()` 已有 `submitSeq` 与 `battle_id` 校验（t492/t498）。

## 3. 改动

- `verify.vue`：
  - 新增独立 `let fetchSeq = 0`；`fetchReplay()` 入口 `const seq = ++fetchSeq`；`await` 后与 `catch` 内均先校验 `seq !== fetchSeq || Number(battleId.value) !== id` 再回写。
  - `doReplay()` 的 30ms 回调开头：`if (replayInfo.value !== ri || Number(battleId.value) !== Number(ri.battle_id)) return`（在 `try` 内，`finally` 仍会复位 `replaying`）。
- 新增 `verify_t511_races.test.ts` 两条用例：
  1. 取信息在途时切局并重取：释放旧响应后页面不出现「复现信息」卡；
  2. 重放 30ms 窗口内切局：`verifyReplay` 不被调用且不出现本地裁定块。

## 4. 验证

- RED（临时 stash 掉 `verify.vue` 修复）：**2 failed (2)**。
- GREEN：verify 目录 **8 文件 / 30 用例通过**（含 t491/t492/t498 既有用例不回归）。
- 门禁：`pnpm type-check`、`pnpm run lint`、`pnpm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）通过。
- 全量：`pnpm test` → **329 文件通过 | 1 跳过（330）；2907 用例通过 | 2 跳过（2909）**。

## 5. 遗留风险

- `fetchReplay()` 仍在 `fetching` 时提前返回：切局后旧响应被丢弃，但新局不会自动发起请求，需玩家再点一次「取复现信息」。这是有意的最小改法（并发请求不在本任务范围）。
- 未做真机走查；竞态以挂起 Promise 的组件测试验证。
