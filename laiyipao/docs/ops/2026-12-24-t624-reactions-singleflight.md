# t624 修复 reactions.vue 双入口重复请求（t619-1）

## 1. 背景与问题证据
- t619 只读巡检候选 1：`laiyipao/miniapp/src/pages/reactions/reactions.vue:460-468` 的 `onLoad` 与 `onMounted` 各调 `loadPage()` 与 `loadRdiImpact()`，注释称「本身幂等」，但两函数无 `pageLoaded` / `loadInflight` 门闸；H5 双入口首屏各发两轮 `fetchConfigIfVersion`、`fetchLoadout`、`fetchMyReactionDamageImpact`，弱网下 RDI 响应可能乱序覆盖。
- 既有范式：`laiyipao/miniapp/src/pages/equipment/equipment.vue:603-634` 的 `pageLoaded` + `loadInflight` 单飞门闸；`reactions.vue:112-129` 的两处 `LoadErrorCard @retry="loadPage"`、`:46` 的 `@retry="loadRdiImpact"` 必须保留可用。

## 2. 根因与方案
- 根因：`loadPage()` / `loadRdiImpact()` 直接发起请求，无在途/已加载守卫，双入口无法合并。
- 最小方案（仿 equipment.vue，不改接口/后端/契约测试）：
  1. 新增 `pageLoaded` / `loadInflight`，把原 `loadPage` 改为 `doLoadPage()`，末尾 `pageLoaded = !configLoadError.value && !loadoutLoadError.value`；任一失败保持 `pageLoaded=false`，`LoadErrorCard @retry` 才能重拉。外层 `loadPage()` 命中 `pageLoaded` 直接返回，否则复用同一 `loadInflight`。
  2. 新增 `rdiLoaded` / `rdiInflight`，把原 `loadRdiImpact` 改为 `doLoadRdiImpact()`；成功或 404（诚实空态）置 `rdiLoaded=true`，网络/5xx 保持 false 供重试；外层 `loadRdiImpact()` 单飞复用 `rdiInflight`。
  3. `onLoad` / `onMounted` 继续调用两函数，注释更新为「由单飞门闸保证首屏只发一轮请求」；`@retry` 绑定不变。

## 3. 改动清单（仅 laiyipao/）
- `laiyipao/miniapp/src/pages/reactions/reactions.vue`：:447-480 单飞门闸与 `doLoadPage` / `loadPage`；:465 双入口注释；:527-577 `doLoadRdiImpact` / `loadRdiImpact` 与 `rdiLoaded` 语义。
- `laiyipao/miniapp/src/pages/reactions/reactions.test.ts`：导入 `triggerUniHook`（`src/test/uni-app-stub.ts`），末尾新增 t624 RED→GREEN 用例：mount + 手动触发 `onLoad` 模拟 H5 双入口，断言 `fetchConfigIfVersion` / `fetchLoadout` / `fetchMyReactionDamageImpact` 各只调用 1 次。
- 本台账：`laiyipao/docs/ops/2026-12-24-t624-reactions-singleflight.md`。

## 4. 验证结果
- RED（未改 `reactions.vue`）：`npx vitest run src/pages/reactions/reactions.test.ts --config vitest.config.ts` → `1 failed | 10 passed (11)`，失败 `AssertionError: expected "vi.fn()" to be called 1 times, but got 2 times`（:386 `fetchConfigIfVersion`）。
  - 注：首轮测试未触发 `onLoad` 时误绿（stub 不自动触发 uni 生命周期），补 `triggerUniHook(wrapper.vm, 'onLoad')` 后才复现真实双入口。
- GREEN（合同 verify 第 1 条）：`cd laiyipao/miniapp && npx vitest run src/pages/reactions/reactions.test.ts src/pages/reactions/reactions_r19_impact.test.ts` → `2 passed (2)` 文件、`16 passed (16)` 用例。
- 静态与全量：`cd laiyipao/miniapp && npm run type-check && npm run lint && npm run a11y:check && pnpm test` exit 0；`a11y:check` OK · 7 WCAG 2.2 AA rules · 3 fixed scenes；全量 `332 passed | 1 skipped (333)` 文件、`2935 passed | 2 skipped (2937)` 用例。
- 合同 verify 第 2 条 `cd laiyipao/miniapp && npm run type-check` 已随上述链式命令通过（exit 0）。

## 5. 遗留风险与边界
- `pageLoaded` 为组件实例级布尔，仅首次成功加载后短路；若运行时需「返回页面刷新」语义，本页面未接 `onShow`（既有设计），未扩大改动范围。
- `rdiLoaded` 在 404 时置 true，表示端点未铺开的诚实空态不再重复请求；网络/5xx 可经 `LoadErrorCard @retry` 重拉。
- 未做真机浏览器走查，验收基于 jsdom 挂载（含 `triggerUniHook` 模拟 H5 双入口）、定向套件与全量静态门禁。
