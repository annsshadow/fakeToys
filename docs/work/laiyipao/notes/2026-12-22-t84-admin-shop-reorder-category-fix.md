# t84 — 修复 t81 对 t80 的复核：按分类子序列重排

- 日期：2026-12-22
- 来源：t81 复核 954e9951f（t80）结论 needs_revision。
- 范围：`D:\WORKSPACE\fakeToys\laiyipao\admin` + `docs/work/laiyipao/notes`；未改 server/miniapp，未推远端。

## 1. 问题与证据（t81）

- F1（blocker）：旧 `EconomyView.vue:378-379` 用 `shop.value.map(s => s.id)` 发整张表 id，但表格 `:data="shop"` 混排所有分类；t68 服务端只接受**同一分类**（note §3：跨分类 → 400 bad_input）。真实种子商城 5 个分类，实测 ids 可为 `[boost,currency]`，每次上移/下移必 400。旧 `isFirstShopItem`/`isLastShopItem` 也按全局列表判定，跨分类边界语义错。
- F2（low）：旧 `tests/ContentView.test.ts:1766-1791` 用合法 `coin:100`，旧双解析只在失败分支二次读取，所以注入还原双解析仍全绿（用例空转）。
- 小瑕疵：`bad_json` 文案「服务端返回无效数据」语义不准（bad_json 是请求体错误）。

## 2. 修复

- `src/views/EconomyView.vue:351-363` 新增 `rowsOfCategory(category)`，`isFirstShopItem`/`isLastShopItem` 改为在分类子序列内判首尾。
- `src/views/EconomyView.vue:381-385` `moveShopItem` 先取同分类子序列，按该行在子序列中的下标交换，只发该分类的 id 组；无相邻同类项时直接返回。
- `src/views/EconomyView.vue:371` `bad_json` 文案改为「排序请求格式有误，请刷新列表后重试」。
- `tests/EconomyView.test.ts:31,67-68,93-103`：`reorderShopItems` 默认 mock 按当前 fixture 的 id→category 映射模拟 t68，跨分类 ids 直接 reject `ApiError(400, bad_input)`，杜绝假绿。
- `tests/EconomyView.test.ts:503+`：新增常驻多分类用例（currency/boost 各两项、交错展示），断言首尾按钮按分类禁用、两次重排分别只发 `[3,1]` / `[4,2]`、无「排序参数无效」。
- `tests/ContentView.test.ts:1766+`：改用非法 `coin:0` 走失败分支，读取计数精确为 1；旧双解析实现会读到 2 次。

## 3. 先红后绿与注入反证

- 实现前 RED：定向 3 文件 156 用例 → 2 failed（多分类首尾断言 + bad_json 文案）。
- 修复后 GREEN：定向 3 文件 156 passed；全量 94 文件 1073 passed | 2 skipped (1075)。
- 注入反证 1：把 `EconomyView` 临时还原成全局 ids / 全局首尾 → 定向 1 failed（多分类用例精确变红），try/finally 还原。
- 注入反证 2：把 `submitCode` 临时还原成 `parseReward` + `rewardErrorText` 双解析 → 定向 1 failed（ContentView 用例精确变红），try/finally 还原。
- 还原后校验：两个源文件字节与注入前一致，再跑定向/全量/两套 typecheck 全绿。

## 4. 验证命令

- `node node_modules/vitest/vitest.mjs run tests/EconomyView.test.ts tests/ContentView.test.ts tests/api-index.test.ts --reporter=dot` → 3 files / 156 tests passed，18.75s。
- `node node_modules/vitest/vitest.mjs run --reporter=dot` → 94 files / 1073 passed | 2 skipped (1075)，38.17s。
- `node node_modules/vue-tsc/bin/vue-tsc.js --noEmit` → EXIT=0。
- `node node_modules/typescript/bin/tsc --noEmit -p tsconfig.vitest.json` → EXIT=0。

## 5. 遗留

- t80 note 中 server `KNOWN_UNSERVED` 对 `PUT /admin/shop/reorder` 的豁免仍需 server 侧删除；本任务不改 server。
- 仍以 admin 侧契约与 mock 验证为主，真实多分类端到端联调待 t85 独立复核/环境就绪。
