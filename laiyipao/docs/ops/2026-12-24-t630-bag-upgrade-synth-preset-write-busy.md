# t630：bag.vue 升级/熔炼接入 presetWriteBusy 共享写守卫

日期：2026-12-24
任务：t630（t619-2）；attempt `419e1811-7d94-4e04-960e-dba274b73f02`
范围：仅 `laiyipao/`

## 1. 背景与问题
`laiyipao/miniapp/src/pages/bag/bag.vue:1148` `doUpgrade` 与 `:1191` `doSynthesize` 仅用 `upgrading` / `synthesizing` 防连点；`presetWriteBusy` 于 `:734/760/906/961/987/1280/1297/1381/1405/1422/1437` 已被预设、洗练、宝石、装备、槽位等所有同批资源写入口共用，但升级/熔炼漏网。升级在途点应用预设/洗练/穿戴，或熔炼确认弹窗/写请求在途时点其他入口，会用旧快照覆写 wallet/build/loadout/gems，注释宣称的互斥语义不成立。

## 2. 根因
`doUpgrade` / `doSynthesize` 的入口守卫只看局部 `upgrading` / `synthesizing`，未检查也没有置位 `presetWriteBusy`；`finally` 只复位局部锁。

## 3. 改动（精确路径）
- `laiyipao/miniapp/src/pages/bag/bag.vue`：
  - `doUpgrade` 入口 `if (upgrading.value !== null || presetWriteBusy.value) return`；置位 `upgrading.value = skillId` 同时 `presetWriteBusy.value = true`；`finally` 复位 `presetWriteBusy.value = false`。
  - `doSynthesize` 入口 `if (synthesizing.value !== null || presetWriteBusy.value) return`；确认弹窗前置位 `synthesizing.value = r.output` 同时 `presetWriteBusy.value = true`；`finally` 复位。
- `laiyipao/miniapp/src/pages/bag/bag_upgrade_synth_crosswrite_inflight.test.ts`（新增）：仿 `bag_wash_crosswrite_inflight.test.ts` / `bag_gear_crosswrite_inflight.test.ts`，挂起首个写构造在途窗口，3 条 RED→GREEN 用例：
  1. 升级在途时应用预设/洗练/穿戴均不交叉写（`saveLoadout`/`washGem`/`saveEquippedEquipment` 均 0 次）；
  2. 熔炼在途时应用预设/洗练不交叉写；
  3. 应用预设在途时升级/熔炼不交叉写（`upgradeSkill`/`synthesizeSkills` 均 0 次）。

## 4. 验证
- RED（未改 `bag.vue`）：`3 failed (3)`，三条均因第二笔写实际发出（`expected "vi.fn()" to not be called at all, but actually been called 1 times`）。
- GREEN（改后）：合同 verify 第 1 条 `npm run type-check` + 第 2 条 `npx vitest run src/pages/bag/bag.test.ts` 均 exit 0；定向 5 文件（`bag_upgrade_synth_crosswrite_inflight` / `bag_upgrade_double_click` / `bag_wash_crosswrite_inflight` / `bag_gear_crosswrite_inflight` / `bag.test`）**62 passed (62)**。
- `npm run lint`、`npm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）、全量 `pnpm test`：**333 文件通过 | 1 跳过（334）；2938 用例通过 | 2 跳过（2940）**。
- 分组提交仅 laiyipao/：`test` / `fix` / `docs` 三笔（`6f631cba5` / `797762284` / `fe34a1f57`）。

## 5. 遗留风险
- 新增共享锁会让升级/熔炼在途时其他同批写入口静默早退（无 toast），与既有 `presetWriteBusy` 全部入口行为一致，不引入新交互语义。
- 熔炼确认弹窗待决期间也持有 `presetWriteBusy`，与 `doWash` 既有范式一致；用户取消弹窗后 `finally` 复位。
- 验收基于 jsdom 挂载与全量 vitest + 静态门禁，未做真机浏览器走查；其它目录并行改动未触碰。
