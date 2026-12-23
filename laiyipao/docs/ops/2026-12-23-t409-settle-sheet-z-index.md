# t409：结算面板 z-index 被 HUD 遮挡（t372 回归修复）

- 任务：t409（attempt 2）
- 目录：laiyipao/miniapp

## 1. 问题

t406 独立验收 t372 失败：`.sheet.polish-surface` 只加了 `max-height`/`overflow-y`，没有设 `z-index`；顶部 HUD `.overlay-top` 是 `z-index:2`（`battle.vue:3193-3197`），把结算面板整个盖住。1264×771、390×844、768×1024 下「通关」标题、★、击杀/漏怪/反应/分数、金币体力全部被遮挡且滚不出来；844×390 只是恰好命中了 `@media (max-height: 480px)` 紧凑档的 `.sheet{z-index:5}` 才正常。t372 的限高/滚动只解决「内容出屏」，不解决「层级」。

## 2. 依据

- 结算面板是终局结论与唯一操作入口，必须压过常驻 HUD；与紧凑档既有取值保持一致用 `z-index:5`。
- 层级问题只能靠真实渲染验证：jsdom 无布局与命中测试，因此契约层锁「规则数值」，浏览器层做 `elementFromPoint` 命中。

## 3. 改动

- `laiyipao/miniapp/src/pages/battle/battle.vue:3518-3527`：`.sheet.polish-surface` 增加 `z-index: 5`（并补注释说明 t409），其余尺寸/滚动样式不变。
- `laiyipao/miniapp/src/pages/battle/battle_t372_settle_sheet_fit.contract.test.ts`：新增 2 条契约——① 结算 sheet 的 `z-index` 必须显式存在且大于 `.overlay-top` 的 `z-index`；② 结算标题 `.result-title` 必须位于结算 sheet 的模板块内。

## 4. 验证

- 契约 RED（修复前）：`pnpm -s test src/pages/battle/battle_t372_settle_sheet_fit.contract.test.ts` → **1 failed | 5 passed (6)**，失败：`结算 sheet 必须有显式 z-index: expected 0 to be greater than 0`。
- 契约 GREEN（修复后）：同命令 → **6 passed (6)**，exit 0。
- 定向回归：`... src/pages/battle src/styles/polish.contract.test.ts` → **25 文件 / 357 用例通过**（t372 记录为 354；357 = 354 + t409 新增 2 + t404 F2 1，全部通过，无回归），exit 0。
- 门禁（全部 exit 0）：`type-check`、`lint`、`a11y:check`（`[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`）。
- 真实浏览器命中测试：用 jsdom 挂载结算态导出的真实 DOM + H5 构建产物的真实 CSS，在精确的 1264×771、390×844、768×1024 三个 iframe 视口测量：
  - 三视口均 `hudZ=2`、`sheetZ=5`、`overflowY=auto`、标题与 4 个数值 `inViewport=true` 且 `elementFromPoint` 命中自身、`hitInHud=false`；
  - 1264×771 与 768×1024 下 sheet `scrollHeight`（1961 / 1216）大于 `clientHeight`（770 / 1023），内容超出可滚动；390×844 下内容一屏内完整显示。
  - 对照 RED：同页把结算 sheet 的 `z-index` 还原为 `auto` 后，1264×771 下标题中心命中 `.hud-row`（`hitInHud=true`），复现 t406 的遮挡。

## 5. 遗留风险

- 浏览器探针是「真实 DOM + 真实 CSS + 真实视口」的静态页，不是完整游玩流程（无后端驱动的一整局）；层级与布局结论适用，运行时交互未复测。
- 结算面板内容超过一屏时按钮仍需滚动才能点到（t372 的既有设计），本次未改变。
- 844×390 紧凑档行为未改动；真实读屏器与移动端真机未测。
