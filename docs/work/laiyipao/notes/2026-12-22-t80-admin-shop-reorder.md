# t80 — laiyipao admin 接入原子商城重排端点

- 日期：2026-12-22
- 范围：`D:\WORKSPACE\fakeToys\laiyipao\admin`（Vue3 后台）及其 API 契约；不改 server/miniapp 源码。
- 依赖：server t68 已提供 `PUT /api/v1/admin/shop/reorder`，契约见 `docs/work/laiyipao/notes/2026-12-21-t68-server-shop-reorder.md` §3。

## 1. 盘点结论与证据

1. 高价值问题：`EconomyView` 上移/下移曾串行发两次 `PUT /admin/shop/{id}`（旧 `src/views/EconomyView.vue:357-384`），两次写之间/server 失败时顺序与界面不一致，非原子。复现：进入 经济 → 商城物品，点任意 上移/下移，抓包可见两个 update 请求；断网/404 时列表与排序不 guaranteed 对齐。
2. 错误反馈不足：旧失败只 `ElMessage.error("排序失败：" + e)`，`ApiError.code` 未分因（404/400/网络）。
3. t65 低危：
   - 排序失败且重拉失败分支无覆盖（旧 `EconomyView.vue:400-409`）。
   - t64 恢复按钮断言用 `toBeFalsy()`，空串也通过。
   - `load()` 因 `loadSeq` 抢先返回 `false` 时 `moveShopItem` 曾误报「未知错误」。
   - `ContentView.submitCode()` 先 `parseReward(...)` 再 `rewardErrorText(reward)`，同一奖励文本解析两次（旧 `ContentView.vue:632-650,653-690`）。

## 2. 修复（最小外科）

- `src/api/types.gen.ts:318` 新增 `AdminShopReorderResp { category: string; ids: number[]; sort_orders: number[] }`。
- `src/api/index.ts:764-765` 新增 `reorderShopItems(ids: number[])`：一次 `api.put<AdminShopReorderResp>('/admin/shop/reorder', { ids })`；契约字段（body 整组 id、响应 category/ids/sort_orders）在 `tests/api-index.test.ts:250-261` 断言。
- `src/views/EconomyView.vue:360-398`：`reorderErrorText(e)` 对 `not_found`/`bad_input`/`bad_json`/network 给出可读原因；`moveShopItem` 构造新顺序的完整 id 数组后一次 `reorderShopItems(ids)`，保留在途守卫，finally 重拉列表，写失败/重拉失败/并发取消分别提示，不误报成功。
- `src/views/ContentView.vue:633,657-711`：`rewardErrorFrom(parsed)` 接收已解析结果，单码和批量两条提交路径都只 `parseRewardDetail(codeForm.value.reward)` 一次；`defineExpose({ parseReward, rewardErrorText })` 于 `:930` 保留测试入口并满足 vue-tsc。
- 测试：先写 RED 再实现。
  - `tests/api-index.test.ts:250-261` 契约字段；
  - `tests/EconomyView.test.ts:775+` 成功/404/400(bad_input)/400(bad_json)/网络失败/在途连点/重拉失败/loadSeq 抢先；
  - `tests/ContentView.test.ts:1765+` 同步提交区间只读一次奖励输入。

## 3. 验证

RED（实现前）12 failed / 143 passed；完成后：
- `node node_modules/vitest/vitest.mjs run tests/api-index.test.ts tests/EconomyView.test.ts tests/ContentView.test.ts --reporter=dot` → 3 files / 155 tests passed，16.86s。
- `node node_modules/vitest/vitest.mjs run --reporter=dot` → 94 files / 1072 passed | 2 skipped (1074)，31.22s。
- `node node_modules/vue-tsc/bin/vue-tsc.js --noEmit` → EXIT=0。
- `node node_modules/typescript/bin/tsc --noEmit -p tsconfig.vitest.json` → EXIT=0。

## 4. 待 server 侧处理（本任务不改 server）

- t68 note 中 `KNOWN_UNSERVED` 豁免包含 `PUT /admin/shop/reorder`；admin 已接入，请 server 负责人在一致性测试中删除该豁免，避免端点被长期标记为未服务。
- 本任务未改 server/miniapp 源码；未推远端、未部署、未写真实凭据。

## 5. 遗留风险

- 仅验证 admin 侧契约（api helper + mock）；真实端到端联调需 server 测试环境就绪后由 t81/独立验证覆盖。
- `AdminShopReorderResp` 来自 tygen 生成类型；若 server 契约后再改字段需重新生成并复核。
