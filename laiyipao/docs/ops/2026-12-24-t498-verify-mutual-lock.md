# t498：verify 并发互锁、battle_id 校验口径与旧卡清理（t496-1/2/3）

## 1. 问题

验真页 `laiyipao/miniapp/src/subPackages/extra/pages/verify/verify.vue` 三个入口级缺口：

- **t496-1**：伪造哈希提交在途时（`falsifying`），点「本地重放并提交」仍会启动重放并再次提交 `verifyReplay` —— 两个入口并发提交。
- **t496-2**：切 `battle_id` / 重新取复现信息后，上一局的 `submit` 响应仍写回裁定卡与验真记录。
- **t496-3**：取复现信息的 battle_id 校验是 `!id || id < 1`，提交是 `!Number.isInteger(id) || id < 1`；`1.5`、`Infinity` 在取信息侧会发出请求。
- 附带低项：点「本次验真记录」回填 battle_id 时不清上一局的裁定卡/错误。

## 2. 依据

- `verify.vue:522-554`（改前）`doReplay()` 只守 `replaying`；`verify.vue:559-576` `doFalsify()` 已守 `falsifying || replaying`（t491），反向缺互锁。
- `verify.vue:467-492`（改前）`fetchReplay()` 的 `if (!id || id < 1)`；`verify.vue:498-502` `submit()` 的 `if (!Number.isInteger(id) || id < 1)`。
- `verify.vue:307-309`（改前）`refillBattleId()` 只改 `battleId`。
- t496-2 已在 t492 修复（`821c21a98`）：`submitSeq` 在 `fetchReplay` 入口自增，回写前校验序号与当前 id；由 `verify_t492_submit_race.test.ts` 覆盖，本次不重复改动。

## 3. 改动

- `verify.vue`：
  - `doReplay()` 守卫改为 `if (replaying.value || falsifying.value) return`（与 `doFalsify` 对称）。
  - `fetchReplay()` 校验改为 `!Number.isInteger(id) || id < 1`，与 `submit` 同口径。
  - `refillBattleId()` 回填后清 `result` / `outcome` / `errMsg`（历史记录列表保留）。
- 新增 `verify_t498_mutual_lock.test.ts` 三条用例：
  1. 伪造提交在途时点重放：`verifyReplay` 仍只调用 1 次；
  2. `battle_id = 1.5` 时取复现信息不发请求并提示；
  3. 有裁定卡时点验真记录回填：裁定卡与本地裁定块撤下。

## 4. 验证

- RED（临时 stash 掉 `verify.vue` 修复）：新用例 **3 failed (3)**（`expected "vi.fn()" to be called 1 times, but got 2 times`；`expected "vi.fn()" to not be called at all, but actually been called 1 times`；`expected true to be false`）。
- GREEN：verify 目录 **7 文件 / 28 用例通过**（含 t491、t492 既有用例不回归）。
- 门禁：`pnpm type-check`、`pnpm run lint`、`pnpm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）通过。
- 全量：`pnpm test` → **328 文件通过 | 1 跳过（329）；2905 用例通过 | 2 跳过（2907）**。

## 5. 遗留风险

- 用例 3 最初沿「重放→提交」路径构造裁定卡，受假定时器与用例顺序交互影响不稳定；已改为走「伪造哈希」路径（无定时器）构造，避免跨用例污染。
- `doFalsify` 在 `fetchReplay` 在途时未互斥（取信息不提交，无重复副作用），不在本任务范围。
- 未做真机走查；并发以挂起 Promise 的组件测试验证。
