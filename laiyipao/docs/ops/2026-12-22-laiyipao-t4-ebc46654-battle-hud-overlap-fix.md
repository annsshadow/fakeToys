# T4 战斗进展 HUD 遮挡战场修复台账

- 任务：t4 [lyp-priority]（implementation）
- Attempt：c984538c-9ff3-448e-869c-93f890153703
- 子项目：laiyipao/miniapp（Vue3 + uni-app H5）
- 真父提交：17c6b85caf157ece5191a16b11dc04e0dd3220d2
- 本修复提交：dc30a7077bd747083fa5e978482aa8af5a4b51f2
- 执行主体：未记录（原台账未署名）。
- 日期：2026-12-22（取自文件名）。
- 判定：未记录（原台账未给 PASS/FAIL；§4 为实跑验证结果）。
- 写域：3 实现/测试文件 + 本台账，均位于 `laiyipao/`
- 脱敏级别：0 真值；仅使用 loopback `http://127.0.0.1:5174/` 与 `http://127.0.0.1:3000/`

## 1. 缺陷背景与基线取证

原 `laiyipao/miniapp/src/pages/battle/battle.vue` 把 `.overlay-top` 作为 `position:absolute` 浮层压在整屏 `canvas` 上。真实浏览器（headless Playwright）基线测量：

- 桌面视口 1264×771：canvas `y=0,height=771`；`.overlay-top` `y=0,height=326.484375`，覆盖画布顶部约 42.3%。
- `.r27-progress-text`（"本波 0/3 · 0.0%"）位于 `y=74..86`，直接压在战场顶部；`.r27-ai-note`、R24 敌人元素层、反应说明继续向下扩展遮挡。
- 横屏 844×390 与移动竖屏 390×844 同样存在浮层覆盖；矮视口下信息条内容更长，波次/进度与控制按钮易被挤出或压住战场。

根因不是渲染层坐标错误，而是 DOM 布局层把 HUD 与画布叠在同一区域：HUD 内容持续增长，画布仍按整屏尺寸绘制，1000×1000 战场的上部被文字覆盖。

## 2. 修复方案与取舍

选择"文档流独立信息条 + 独占画布舞台"，而非继续调浮层透明度或 z-index：

- `laiyipao/miniapp/src/pages/battle/battle.vue`
  - `.battle-page` 改 `display:flex; flex-direction:column`。
  - `.overlay-top` 改 `position:relative; flex:0 0 auto; max-height:min(36vh,240px); overflow-y:auto; overscroll-behavior:contain; background:var(--bg); border-bottom:1rpx solid var(--border-soft)`；自身独立占高，不再覆盖画布。
  - 新增 `.canvas-stage { flex:1 1 auto; min-height:0; overflow:hidden; pointer-events:auto }`，canvas 移入其中；H5 用 `getBoundingClientRect()`、小程序用 `selectorQuery.boundingClientRect()` 实测舞台尺寸，同步 `canvasW/canvasH` 与 renderer viewport，单测桩取不到时回退原窗口尺寸。
  - 加入 `ResizeObserver` + `window.resize` 节流重算，`onUnload`/`onHide` 清理；`onShow` 主动重算。
  - R24 元素层默认只显示首行，并追加可见文案"另有 N 只敌人 · 展开看全部元素层"；新增可键盘操作的 `.r24-detail-toggle`，展开后全量敌人行与 AI 依据可读，收起时滚动回信息条顶部。
  - 矮视口（max-height:480px）压缩 HUD、控制按钮提前排序、选牌/结算 sheet 可滚动且 z-index 高于信息条；`prefers-reduced-motion` 下禁用 hp-fill 与 help-chip 动画。
  - 按队长复核，保留 `.overlay-top { pointer-events:auto }` 以支持详情滚动；同步修正 2328/2352/2357/2386/2673/2847/2946/3385 附近过期注释，消除"父级 pointer-events:none"错误描述。

取舍依据：信息条与画布在文档流中前后排布，auto 只影响信息条自身区域，不拦截画布手势；真浏览器 `elementFromPoint` 已证实画布中心命中 `.canvas-stage` 而非 `.overlay-top`。若统一回退 none，会牺牲详情滚动，故选择保留 auto 并纠正注释。

## 3. 测试契约

- A `laiyipao/miniapp/src/pages/battle/battle_r31_hud_dock_layout.contract.test.ts`：147 行，源码级断言覆盖 flex 文档流、overlay 独立高度与滚动、canvas-stage 独占、动态测量与 viewport 同步、矮视口压缩、reducedMotion、R24 折叠摘要与展开、pointer-events 注释一致性。
- M `laiyipao/miniapp/src/pages/battle/battle_r24_element_hud.test.ts`：新增三敌人折叠/展开用例，断言首行可见、后两行 `display:none`、省略数文案逐字、展开后全部可见。VTU 的 `isVisible()` 对自定义 view 桩不可靠，改用 `attributes('style')` 正则判定。
- M `laiyipao/miniapp/src/styles/visual_structure.contract.test.ts` 未改：全量测试曾因紧凑媒体查询把 `.battle-sigil-rail` 放在逗号列表末尾而被旧朴素块匹配误命中；本次把该选择器移到紧凑规则首位，canonical 块的 `var(--glass-bg)` 保持不变，契约恢复通过且未放宽断言。

## 4. 验证结果（全部实跑）

- 定向 3 文件：24/24 passed（R24 HUD、R31 布局契约、visual_structure 契约）。
- 全量 `npm test`（workdir `laiyipao/miniapp`）：EXIT 0，316 files passed / 2782 tests passed；1 file / 2 tests skipped（仓库既有 skip，非本次引入）。注（2026-12-23）：同日 R53 HUD 修复后现量为 317 files / 2788 tests（最后可信来源：`laiyipao/docs/ops/2026-12-22-t53-battle-hud-and-canvas-fix.md:45`），本行 316/2782 为当时实测快照。
- `npm run build:h5`：EXIT 0，Build complete。
- `npm run type-check`：EXIT 0；`npm run lint`：EXIT 0；`npm run a11y:check`：EXIT 0（`[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`）。
- Playwright 三视口（844×390 reduce、390×844 reduce、1264×771 no-preference）：进入关卡→战斗推进→查看进展→暂停/倍速→结算路径无 consoleErrors；遮挡检测全部 PASS。
- `elementFromPoint` 三视口：画布中心 `inOverlayTop:false`、`inCanvasStage:true`；拖动/点击无错误。
- R24 截断专项：折叠态仅首行有非零 rect，后两行零 rect，`rowsMaxHeight:none`、`overflow:visible`；展开后三行全可读；overlay 与 canvas 位置不随展开变化。

## 5. 精准提交

- `dc30a7077bd747083fa5e978482aa8af5a4b51f2` — fix(laiyipao): t4 战斗进展 HUD 改为独立信息条并消除战场遮挡
  - `laiyipao/miniapp/src/pages/battle/battle.vue`
  - `laiyipao/miniapp/src/pages/battle/battle_r24_element_hud.test.ts`
  - `laiyipao/miniapp/src/pages/battle/battle_r31_hud_dock_layout.contract.test.ts`
- 本台账文档单独提交，便于按精确路径回溯。

## 6. 遗留风险与边界

- 真浏览器验收为 H5 headless；小程序原生真机未实跑。`measureStageBox()` 在 H5 走 DOM、在小程序走 selectorQuery，若两者均不可用则回退原窗口尺寸，理论上可能恢复部分遮挡；已由契约测试钉死回退仅用于无布局信息的测试桩。
- 信息条 `pointer-events:auto` 会接管其自身区域的滚动/点击；这是已验证的可接受取舍，但未来若把 HUD 重新改为覆盖画布，需立即回退为 none 并保留子项 auto。
- 全量测试仍有仓库既有的 1 file / 2 tests skipped，本次未触碰；非本次失败。
- 未改外部服务、凭据、生产数据；部署由 captain 统一协调。
