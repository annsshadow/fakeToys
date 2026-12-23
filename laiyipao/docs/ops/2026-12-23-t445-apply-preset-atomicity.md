# t445：应用预设多步写入非原子（t438-①）

## 1. 问题

`bag.vue` 的 `doApplyPreset` 一次要写四处：出战技能 → 整组装备 → 卸下全部已佩戴宝石 → 逐颗佩戴预设宝石。任一步失败（网络、服务端 4xx/5xx）时原实现只 toast 错误：

- 不回滚：技能/装备可能已改、宝石可能已卸了一半；
- 不重拉：宝石网格停在应用前的旧佩戴态，玩家看到的「已佩戴」与服务端不一致；
- 之后再手动操作，容易基于错误状态做决策（把已卸下的宝石当成还戴着）。

## 2. 依据

- t438-① 的修复口径：失败 best-effort 回滚 + finally 无条件 `loadGems()`（或服务端原子 apply）。
- 本页既有约定：`loadGems()` 内部吞错并把原因上屏（`gemsLoadError`），不会抛出；`persistLoadout()` 失败返回 false；`presetWriteBusy` 是宝石/预设写入口的共享互锁（R287）。

## 3. 改动

`laiyipao/miniapp/src/pages/bag/bag.vue`（仅 `doApplyPreset`）：

- 进入时快照：`prevSkills`（store.loadout）、`prevEquipment`（myEquipments 的 id）；
- 逐步记录：`skillsWritten` / `equipmentWritten` / `removedGems` / `appliedGems` / `allWritesDone`；
- `catch`：先卸掉本次已戴上的（逆序），再按原顺序戴回原来的宝石，然后写回技能与装备。每一步单独 try/catch，不因回滚失败而中断；
- 只在写入未全部完成时回滚：若所有写入已完成、仅刷新失败，预设其实已生效，不应撤销；
- `finally`：复位 busy 标志后**无条件** `await loadGems()`，界面最终以服务端列表为准，不会停在半截佩戴态。

`laiyipao/miniapp/src/pages/bag/bag.test.ts`：新增用例「t445：应用预设中途失败 → 尽力回滚已卸宝石并重拉，不停在旧佩戴态」：当前佩戴 id=5，预设宝石 [7,8]，`equipGem` 第二颗 reject，断言 7 被卸下、5 被戴回、`fetchGems` 至少再拉两次、错误 toast 且不显示「已应用预设」。

## 4. 验证

- RED（改前）：`pnpm -s test src/pages/bag/bag.test.ts` → **1 failed | 45 passed (46)**，`AssertionError: expected "vi.fn()" to be called with arguments: [ 7 ]`（半途戴上的 7 未被卸下，也没有重拉）。
- GREEN（改后）：同一命令 → **46 passed (46)**。
- 门禁：`pnpm type-check`、`pnpm lint`、`pnpm a11y:check`（`[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`）全部通过。
- 全量：`pnpm -s test` → **324 文件通过 | 1 跳过（325）；2880 用例通过 | 2 跳过（2882）**。

## 5. 遗留风险

- 回滚是 best-effort：回滚调用本身也可能失败（此时服务端仍是半截状态，只有宝石网格靠 `loadGems` 收敛；技能/装备 UI 依赖各自响应）。彻底一致需要服务端提供原子 apply 接口。
- `presetWriteBusy` 只在本页实例内互锁；多标签页/多端并发写预设仍可能互相覆盖（既有问题，不在本次范围）。
