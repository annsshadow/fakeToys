# t312：战斗页 H2-H6 键盘可达、加载反馈、层叠与测试批次

> 元数据补录（t396，来源：团队任务记录与提交历史）：
> 任务 t312 · attempt cdb24bdb-8940-43f5-8ac2-e1397fcb0c26 · 执行主体 lyp-owner · 日期 2026-12-23 · 状态 completed。
> 独立结果：t320 独立验收 → PASS（lyp-verifier，另报 1 个非阻断缺陷）；其余不可证字段不填。

- 任务：t312（来自 t310 清单 H2-H6）
- 目录：laiyipao/miniapp

## 1. 问题

- H2：战斗页大量可点元素只有 `@click`，键盘无法触达/触发：手牌、弃牌、
  放弃、暂停/继续、倍速、音效、跳过选牌、重试渲染、结算面板各按钮。
- H3：开局与结算上报在途没有明确状态；`retryStart` 无单飞，连点会并发
  两轮 setup（可能重复申请凭证/扣体力）。
- H4：暂停遮罩是整页绝对定位（z-index 30），压住顶部 HUD（z-index 2），
  暂停时波次/击杀/防线等关键读数全部被玻璃层遮住。
- H5：`retryRender`（画布不可用后的重试）没有任何测试。
- H6：选牌 sheet 遮挡战场，是否预期模态需要评估并记录。

## 2. 依据

- `battle.vue`：`.overlay-top` z-index 2；`.pause-overlay` 整页 inset 0、
  z-index 30；`.canvas-stage` position:relative（画布容器）。
- `battle.vue` 既有键盘模式：help-chip / 图例 / 时间线抽屉已有
  `role="button" tabindex="0" @keydown.enter @keydown.space.prevent`。
- `logicIntervalMs(1) = TICK_MS = 50ms`（render/canvas.ts:136，engine.ts:260），
  用于证明失败重试后只有一条降级时钟。

## 3. 改动

`laiyipao/miniapp/src/pages/battle/battle.vue`：

- H2：给上述元素补 `role="button" tabindex="0"` 与 Enter/Space 触发，
  图标按钮补 `aria-label`，倍速补 `aria-pressed`，放弃/重试渲染补
  `aria-disabled`；手牌内「弃」用 `.stop` 修饰符阻止冒泡（否则 Enter
  会既弃牌又装备）。
- H3：新增 `starting` / `settling`；开局与结算在途分别渲染
  `role="status" aria-live="polite"` 的加载 sheet；`retryStart` 同步置位
  `starting` 并单飞；`settle()` 用既有单飞守卫 + `finally` 复位。
- H4：暂停遮罩移入 `.canvas-stage`，只盖战场；HUD 信息条不再被遮挡，
  暂停时仍可读可点（放弃/音效等）。补充短屏滚动（overflow-y:auto）。

`laiyipao/miniapp/src/pages/battle/battle.test.ts`：

- 新增 describe「battle.vue t312 键盘可达与加载反馈」12 个用例：
  H2 倍速键盘切换、暂停/继续键盘、手牌与弃牌键盘（弃牌不冒泡）、
  音效/放弃键盘、结算按钮键盘跳转；H3 开局加载态出现与消失、
  重试连点只跑一轮 setup、结算加载态出现与消失；
  H4 暂停遮罩位于 `.canvas-stage` 内且 HUD 不被包含；
  H5 重试渲染成功恢复画布（不重新申请凭证、不重复扣体力）、
  重试仍失败时降级时钟只有一条、连点只重建一次。

## 4. 验证

- RED：把 `battle.vue` stash 回旧代码跑 t312 用例：9 failed / 3 passed
  （H5 三条按设计在旧代码上也通过 —— 它们是给既有 retryRender 补测试，
  不是修 bug）。
- 修复后：`pnpm vitest run src/pages/battle/battle.test.ts` 106/106 通过。
- `pnpm type-check`、`pnpm lint`、`pnpm a11y:check`（7 条 WCAG 2.2 AA 规则、
  3 个场景）通过。
- 全量 `pnpm test`：320 个测试文件 + 2826 个用例通过（2 个跳过）。

## 5. 遗留风险

- 真机外接键盘/读屏软件上的实际焦点顺序无法在本仓验证；已保证
  tabindex=0 的元素可按 DOM 顺序 Tab 到。
- 本项目只发布 H5（package.json 描述为「H5 端（uni-app）」，无
  mp-weixin 构建脚本），keydown 处理沿用既有模式，不改变小程序端行为。
- H6 结论：选牌 sheet 是**预期模态** —— 引擎在 `card_select` 相位停步，
  玩家必须选卡或跳过才能继续；sheet 是底部覆盖层（z-index 5，高于 HUD），
  遮挡战场是设计使然，不视为缺陷，本次不改。
- H4 只在 jsdom 里做结构断言，真实层叠效果（暂停框居中、玻璃层）未截图验证。
