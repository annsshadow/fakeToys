# t457：bag.vue 应用预设装备回滚取全量已拥有导致同部位重复 400（t448 遗留）

## 1. 问题

`t448` 修了应用预设中途失败时的三段回滚，但 `bag.vue` 的 `prevEquipment` 用 `myEquipments.value.map(e => e.id)` 取了「全部已拥有装备」，包含同部位未装备件。服务端 `SetEquippedEquipment` 对同部位重复 id 返回 400，回滚写入被 `catch {}` 吞掉；`finally` 只 `loadGems()` 不重拉装备，装备行停在半截预设状态且玩家看不到失败原因。

## 2. 依据

- `bag.vue:718-725` `loadEquipment()` 调 `api.fetchMyEquipment()` 并写回 `myEquipments`；`bag.vue:741-743` `equip()` 的正确写法是 `filter(e => e.equipped && e.slot !== target.slot).map(e => e.id)`；`api/client.ts:932-950` `MyEquipment` 区分 `owned` 与 `equipped`。
- `bag.vue:1438` 原 `const prevEquipment = myEquipments.value.map((e) => e.id)` 与服务端唯一部位约束冲突；`bag.vue:1476-1507` `doApplyPreset` 的 `catch` 回滚宝石/技能/装备，`finally` 重拉宝石。
- 修复遵循 t448 的「best-effort 回滚 + 以服务端真值重拉」约定，不新增接口、不改服务端。

## 3. 改动

- `laiyipao/miniapp/src/pages/bag/bag.vue`：
  - `prevEquipment` 改为 `myEquipments.value.filter((e) => e.equipped).map((e) => e.id)`，只回滚应用前真正已装备的件；
  - `catch` 的装备回滚改为 `try { await api.saveEquippedEquipment(prevEquipment) } catch { /* 尽力而为 */ }`，并在回滚分支末尾补一次 `await loadEquipment()`（按服务端真值重拉，回滚写入失败也能收敛），`finally` 继续 `loadGems()`。
- `laiyipao/miniapp/src/pages/bag/bag.test.ts`：新增「t457：同部位多件装备时，回滚只写已装备件并重拉恢复原状」——同部位 weapon 两件（id1 已装备、id2 未装备）+ armor id3 已装备，预设装备新 weapon id10、第 2 颗宝石佩戴失败；mock `saveEquippedEquipment` 按真服务端语义拒绝同部位重复；断言回滚提交 `[1, 3]`、`fetchMyEquipment` 调用次数增加、旧剑A/旧甲仍「已装备」且新剑未「已装备」。

## 4. 验证

- RED（改前）：`pnpm vitest run src/pages/bag/bag.test.ts` → **1 failed | 49 passed (50)**，`AssertionError: expected last "vi.fn()" call to have been called with [ [ 1, 3 ] ]`。
- GREEN（改后）：同命令 → **1 文件 / 50 用例通过**。
- 门禁：`pnpm type-check`、`pnpm run lint`、`pnpm run a11y:check`（`[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`）通过。
- 全量：`pnpm test` → **324 文件通过 | 1 跳过（325）；2887 用例通过 | 2 跳过（2889）**。

## 5. 遗留风险

- 只覆盖 `doApplyPreset` 的装备回滚；`toggleEquip` / `equip` 的失败路径此前已按 `filter(e => e.equipped)` 提交，不受本缺陷影响。
- 回滚与重拉是 best-effort 顺序写；若服务端在两次请求之间被其他端改动，以最后一次 `loadEquipment()` 的服务端真值为准。
- jsdom 验证的是状态机与 API 调用序列，未在真机弱网下复测。
