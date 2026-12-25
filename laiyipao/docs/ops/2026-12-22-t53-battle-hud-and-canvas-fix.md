# T53 战斗 HUD 内滚动可见性与 H5 画布获取回归修复台账

- 任务：t53（work；t6 真实收尾验收与分组提交）
- Attempt：90fc9bad-f5da-4884-9c83-baec5ad9b677
- 子项目：laiyipao/miniapp（Vue3 + uni-app H5）
- 真父提交：29c4303275fa7ba9b01558fd696ca1b79991f910（实测 `git rev-parse 1104ea878^`）
- 内容基线：t4 HUD 改造 dc30a7077（仅内容依赖，不是真父）
- 本修复提交：1104ea878efea70f9852c0f7b6226efab6a80656
- 执行主体：未记录（原台账未署名）。
- 日期：2026-12-22（取自文件名）。
- 判定：未记录（原台账未给 PASS/FAIL；§4 为实跑验证结果）。
- 写域：6 实现/测试文件 + 本台账，均位于 `laiyipao/`
- 脱敏级别：0 真值；仅使用 loopback `http://127.0.0.1:5174/`

## 1. 缺陷背景与基线取证

t4（dc30a7077）已把 HUD 从覆盖画布改为文档流信息条。t53 收尾时在真实浏览器发现两处残留：

- **H5 画布获取回归**：`getCanvas()` 以 SelectorQuery 同时具备 `fields`/`nodesRef` 为前置条件，但 H5 的 `uni.createSelectorQuery().in(proxy)` 返回的查询对象只有 `select`，没有 `fields`。结果是 H5 永远走 `renderMode='fallback'`，战场不渲染，只显示「兼容模式」文案。浏览器实测：`uni-canvas` 存在且 `getContext` 可用，但页面逻辑从未初始化它。
- **信息条内部滚动后的可见性**：`.overlay-top` 是 `max-height + overflow-y:auto` 的唯一滚动容器，详情/反应流增长后滚到底部，控制行（暂停/放弃/图例/静音/倍速）随内容移出可视区，进度行也可能被详情顶出视口。

遮挡基线（同一构建注入 t4 之前的绝对定位串）：`overlapPx2=128464`、`progressOverlapPx2=801.6`、画布采点被 HUD 覆盖 `hudPaintLeaks=36`。修复后四视口全部为 0。

## 2. 修复方案与取舍

`laiyipao/miniapp/src/pages/battle/battle.vue`：

- 新增 `scopedSelectorQuery()`：统一 `q.in($scope ?? proxy)` 并 try/catch；`getCanvas()`、`measureStageBox()`、`measureOverlayHeight()` 只判断 `q.select` 是否存在，不再错误要求 `fields`/`nodesRef`（这正是 H5 永不渲染的根因）。
- 新增 `fallbackStageBox(info, hudHeight)`：量不到舞台时用窗口高度减信息条预留高度（矮视口按 44vh/200px 上限）估算，画布最小 120px，避免原生端查询失败时画布又铺满整屏、把遮挡带回来。
- `ResizeObserver` + `onResize`（uni-app）节流重算舞台尺寸，`onUnload`/`onHide` 清理；`onShow` 主动重算。
- 信息条主读数行与控制行改为 sticky：`.overlay-top > .hud-row:first-child { position:sticky; top:0 }`、`.overlay-top > .hud-row-controls { position:sticky; bottom:0 }`，两行都留在文档流内，不覆盖画布；矮视口（max-height:480px）用 `order:1/2` 让控制行首屏可见。
- `r27-ai-summary` 与 `r24-detail-toggle` 补 `aria-expanded` 与 Space 键操作；r101 契约从「battle 全文件禁 aria-expanded」收窄为「帮助图例 dialog 不补」，HUD 里真正可展开的控件按 index/enemies/battles 同一惯例补齐。
- `mode-note` 增加原因说明与「重试渲染」入口，`retryRender()` 不重启战斗、不重扣体力。

取舍：H5 优先直接量 DOM；小程序保留 `$scope` 绑定；两者都不可用才回退估算。sticky 只约束 HUD 自己的滚动容器内部，不改变「信息条在文档流、画布独占舞台」的既有结构。

## 3. 测试契约

- A `laiyipao/miniapp/src/pages/battle/battle_canvas_fallback.contract.test.ts`（3 用例）：H5 SelectorQuery 只有 `select` 时仍能拿到 canvas 节点并初始化；查询缺 `fields` 不得自缚为 fallback；回退舞台盒不小于 120px 且不超过窗口。
- M `laiyipao/miniapp/src/pages/battle/battle.test.ts`：`mockQueryChain` 改为忠实模拟（`in()` 后只有 `select`，`exec` 返回 canvas 节点），新增 H5 无 `fields` 的回归用例；既有用例保持全绿。
- M `laiyipao/miniapp/src/pages/battle/battle_r31_hud_dock_layout.contract.test.ts`（+12 行）：sticky 主读数/控制行、矮视口 order、R24 toggle 的 `aria-expanded`。
- M `laiyipao/miniapp/src/pages/battle/battle_r27_wave_progress.contract.test.ts`：锁 R27 AI 摘要的 `aria-expanded` 与 Space 展开/关闭。
- M `laiyipao/miniapp/src/styles/r101SemanticA11y.contract.test.ts`：图例 dialog 仍禁 `aria-expanded`，并锁 HUD 两处真展开控件。

## 4. 验证结果（全部实跑）

- 定向：`pnpm exec vitest run --config vitest.config.ts src/pages/battle/battle.test.ts src/pages/battle/battle_canvas_fallback.contract.test.ts` → 2 files / 87 tests passed。
- 全量 `pnpm test`：EXIT 0，317 files passed / 1 skipped（i6 e2e 需真实服务），2788 tests passed / 2 skipped。
  - 快照（t267）：该计数为当时实测；后续 miniapp 现量为 320 文件通过 / 1 文件跳过（见 `laiyipao/docs/ops/2026-12-23-t231-miniapp-empty-state-dead-ends.md`）。
- 静态门禁：`pnpm type-check`、`pnpm type-check:test`、`pnpm lint` 均 EXIT 0；`pnpm a11y:check` → `[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`；`pnpm size:check` → 1038 KB / 83 files，预算 1080 KB。
- 浏览器四视口（1264×771 no-preference、844×390 reduce、390×844 no-preference、360×640 reduce）S0–S5 全 PASS：每步 `overlapPx2=0`、`progressOverlapPx2=0`、画布采点被 HUD 覆盖 `hudPaintLeaks=0/144`，进度文本非空且在信息条与视口内。
- 真实游玩闭环：桌面真实入口（首页 → 开始战斗）→ 8× → 选牌 → 结算页与全部结算按钮；844×390 选牌 sheet 在视口内（z-index 5、max-height 100%、overflow-y auto）；844×390 注入结算失败 → 出现 `.settle-error-hint` 与「重试上报」「放弃并退回体力」→ 解除注入点「重试上报」→ 错误消失（retry 后恢复）。
- RED 反证（与 GREEN 并立）：
  - RED-1 静态契约基线：在真父 29c430327 的临时 worktree 放入新 R31 契约 → `2 failed | 10 passed`，EXIT 1（失败项正是 sticky 与 aria-expanded 新断言）；固定版同命令 `12 passed`，EXIT 0。
  - RED-2 注入 `position:static !important` → S1 控制行不可点、S2 进度不在视口；不注入时两态均通过。
  - RED-3 注入 t4 之前的绝对定位串 → `overlapPx2=128464`、`progressOverlapPx2=801.6`、`hudPaintLeaks=36`；不注入时两视口为 0。
- 证据：`%TEMP%\lyp-t6-hud-check\report.json` 与 `fixed/<viewport>/01..06.png`（本地临时证据，未入库）。
- 暂停/恢复与图例开关在首轮四视口实跑通过；最终复跑时手牌 sheet 恰好打开，按规则跳过并在报告事件中记录，未写成 passed。

## 5. 精准提交

- `1104ea878efea70f9852c0f7b6226efab6a80656` — fix(laiyipao): t53 战斗 HUD 内滚动保持读数可见并修复 H5 画布获取回归
  - `laiyipao/miniapp/src/pages/battle/battle.vue`
  - `laiyipao/miniapp/src/pages/battle/battle.test.ts`
  - `laiyipao/miniapp/src/pages/battle/battle_canvas_fallback.contract.test.ts`
  - `laiyipao/miniapp/src/pages/battle/battle_r27_wave_progress.contract.test.ts`
  - `laiyipao/miniapp/src/pages/battle/battle_r31_hud_dock_layout.contract.test.ts`
  - `laiyipao/miniapp/src/styles/r101SemanticA11y.contract.test.ts`
- 本台账文档单独提交，便于按精确路径回溯；未使用 `git add -A`，未触碰其他子项目。

## 6. 遗留风险与边界

- 矮视口（max-height:480px）媒体查询把控制行排在 `order:2`：把信息条滚到最底部时控制行会随内容上移（进度行仍 sticky 在顶部可见）。首屏可暂停/切倍速，滚到底部后需先滚回；未在本次内改，记录为已知限制。
- 真浏览器验收为 H5 headless；mp-weixin 真机/开发者工具未实跑，静态兼容清单见 t20/t56。
- 画布回退估算依赖窗口尺寸与信息条预留比例；若未来 HUD 高度上限再调整，需要同步 `fallbackStageBox` 的 44%/36% 与 200/240 上限。
- 浏览器证据在本地临时目录，不入库；独立验收由 lyp-verifier 在令牌转交后重跑。
- 未改外部服务、凭据、生产数据；部署由 captain 统一协调。
