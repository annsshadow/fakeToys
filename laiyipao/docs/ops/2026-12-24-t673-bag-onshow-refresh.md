# t673 bag.vue 返回背包 onShow 不刷新（买券/改槽位后旧值）

- 任务：t673（implementation），来源 t668 只读同族巡检候选 1
- 子项目：laiyipao/miniapp（Vue3 + uni-app）
- 写域：精确 3 文件，全部在 laiyipao/
- 脱敏级别：0 真值（无端口 / 无凭据 / 无真实地址）

## 1. 背景与问题

t668 对 laiyipao 各页做 onShow 同族只读巡检，候选 1 为背包页。

复现路径：首页 → 背包 → 商城买洗练券（或点「去装机制卡」改出战槽位）→ navigateBack 返回背包。`laiyipao/miniapp/src/pages/bag/bag.vue` 的 `loadMainData()` 只在 `onMounted` 里调用一次，没有 `onShow`，返回复用同实例时读数仍是进入背包时的旧值：

- 道具区洗练券余额 `gem_wash_token` 不刷新（shop.vue:438-440 的旧注释已写明该现实影响：买了券返回背包仍提示没有）；
- 出战槽位 `loadLoadout`、档案、宝石、装备、预设列表均为旧值。

影响面：背包页是改槽位 / 买券 / 应用预设的主要入口，返回后停留在陈旧态会让玩家做出基于旧读数的误判（重复买券、误判无券、误以为槽位未改）。

## 2. 根因

- 只有 `onMounted`，没有 `onShow`：uni-app 返回复用页面实例时 `onMounted` 不再执行，读数永远停在首次加载时刻。
- `loadGems()` / `loadEquipment()` / `loadPresets()` 没有请求序号守卫：一旦加上 onShow，连续触发或与在途请求交叉时，先发的旧响应后到会用旧值覆盖新值。
- `loadMainData()` 的 `loading` / `mainLoadError` / `selected` 也没有在途区分：多轮并发会互相覆盖状态。
- 口径核查：`store.refreshProfile()` 内部已经并行拉 `/wallet`（store/game.ts:502-508），因此钱包余额无需在 `loadMainData()` 里再单独调 `store.refreshWallet()`，加了会与 refreshProfile 重复请求一次 `/wallet`。本修复据此不新增 refreshWallet 调用（此为排除性结论，不属改动）。

## 3. 改动（精确路径）

- M `laiyipao/miniapp/src/pages/bag/bag.vue`：
  - 引入 `import { onShow } from '@dcloudio/uni-app'`。
  - 新增 `loadGems()` / `loadEquipment()` / `loadPresets()` 各自请求序号（`gemsSeq` / `equipmentSeq` / `presetsSeq`），在 await 之后比较 `seq !== xxxSeq` 即丢弃旧响应，失败分支同样丢弃；成功写值、失败写错误态的逻辑不变。
  - 新增 `mainDataSeq`，`loadMainData()` 最新一轮才写 `loading` / `mainLoadError` / `selected`，`finally` 只在最新一轮复位 `loading`。
  - 新增 `initialLoadDone` 门闸：`onMounted` 在 `await loadMainData(); await loadPresets()` 之后置 `true`；新增 `onShow(() => { if (!initialLoadDone || !store.loggedIn) return; void loadMainData(); void loadPresets() })`。首屏由 onMounted 负责，onShow 仅在返回复用时刷新，不造成首屏重复请求。
- M `laiyipao/miniapp/src/pages/bag/bag.test.ts`：新增 2 条 RED→GREEN 用例：
  1. `t673 onShow：从商城/改槽位返回背包，洗练券/槽位/宝石/装备/预设一起刷新`：mount 首屏落定后改写五类 mock 读数，触发 onShow，断言五个请求各多 1 次、槽位名刷新、新宝石 / 新装备 / 新阵型上屏、洗练券行显示 `×2`。
  2. `t673 首屏 onShow 先于 onMounted 完成时，主数据/预设各只拉一次`：onShow 早于 onMounted 完成时，主数据五类请求与预设各恰好 1 次。
- A 本文档 `laiyipao/docs/ops/2026-12-24-t673-bag-onshow-refresh.md`。

## 4. 验证

- RED（未改 bag.vue，仅加用例）：`npx vitest run src/pages/bag/bag.test.ts -t t673` → 1 failed | 1 passed | 87 skipped，失败于 `返回后钱包要重拉（洗练券余额）: expected 1 to be 2`，证明无 onShow 时读数不刷新。
- GREEN：`npx vitest run src/pages/bag/bag.test.ts` → 1 文件 / 53 用例通过。
- 合同 verify 两条（均在 `laiyipao/miniapp` 下）：
  - `cd laiyipao/miniapp && npx vue-tsc --noEmit` → 通过（修复 test 中 TS6133 未使用解构后）。
  - `cd laiyipao/miniapp && npx eslint src/pages/bag/bag.vue` → 0 errors，1 warning（File ignored because no matching configuration was supplied）。
- 静态门禁：`pnpm run lint` 通过；`pnpm run a11y:check` → `[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`。
- 全量：`pnpm test` → 335 文件通过 | 1 跳过（336）；2947 用例通过 | 2 跳过（2949）。

## 5. 遗留风险

- `loadGems()` / `loadEquipment()` / `loadPresets()` 的序号守卫只丢弃写回，请求本身仍会发出；返回时若 onShow 与首屏请求重叠，最新一轮胜出，旧响应被丢弃（预期行为，不产生旧值覆盖）。
- 未做真机浏览器走查，验收基于 jsdom 挂载 + 定向 / 全量 vitest + 静态门禁；onShow 在真实 uni-app 中的触发时机以既有 shop/rank/stage 同族实现为准。
- 洗练券等余额依赖 `store.refreshProfile()` 内部拉取 `/wallet`；若服务端某版本 `refreshProfile` 不再拉钱包，本修复不会单独兜底（当前实现已确认拉取）。
