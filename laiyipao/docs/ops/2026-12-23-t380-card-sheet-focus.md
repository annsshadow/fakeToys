# t380 战场选牌 sheet 的 dialog 语义、焦点闭环与反馈播报

## 1. 背景与依据
- 来源：t377 审计候选 3。`laiyipao/miniapp/src/pages/battle/battle.vue` 的选牌界面（:394 起）是波间必经的模态操作，但只有视觉呈现：
  没有 `role=dialog`/`aria-modal`，读屏无法感知「进入了模态」；打开时焦点不移动（停在背景元素或 body），
  关闭后焦点丢失；`cardChoiceFeedback`（:1229-1240 的选牌建议）纯文本，变化时不会被播报。
- t312 的 H6 结论是「选牌 sheet 是预期模态，不改它的模态行为」；t361 已为暂停遮罩做了焦点闭环与状态播报。
  本次只补语义、焦点与播报，不改选牌的业务行为（取牌/弃牌/跳过仍走原 handler）。

## 2. 改动
- `battle.vue` 选牌 sheet 根节点：加 `role="dialog"`、`aria-modal="true"`、`aria-label="选牌：这一波给你 3 张卡"`。
- `battle.vue` 手牌 `v-for`：加 `ref="handCardRefs"`；脚本新增 `handCardRefs` 与 `cardSheetFocusReturn`，
  `watch(showCards)`：打开时记住 `document.activeElement` 并 `nextTick` 聚焦首张手牌；关闭时归还原焦点，
  原元素已不在文档则退回暂停按钮（`pauseBtnRef`）。不做 Tab 陷阱（本页尚无通用陷阱实现，见 §5）。
- `battle.vue` 选牌反馈：`role="status"`、`aria-live="polite"`、`aria-atomic="true"`，内容仍来自原 computed。
- `battle.test.ts`：新增 describe「battle.vue t380 选牌模态焦点与播报」，3 个用例：
  ① sheet 具 dialog 语义且打开后 `document.activeElement` 是首张手牌；
  ② 反馈是 polite 状态实时区；
  ③ 选牌关闭后焦点归还打开前的元素。

## 3. 验证
- RED（改动前）：`pnpm vitest run src/pages/battle/battle.test.ts -t "t380"` → 3 failed | 113 skipped。
- GREEN（改动后）：同命令 → 3 passed；`pnpm vitest run src/pages/battle/battle.test.ts` → 116 passed。
- 定向回归：`pnpm vitest run src/pages/battle` → 24 files / 337 tests passed。
- 门禁：`pnpm type-check`、`pnpm lint`、`pnpm a11y:check`（7 WCAG 2.2 AA rules · 3 fixed scenes）全部通过。
- 全量：`pnpm vitest run` → 323 files passed + 1 skipped（324），2869 passed + 2 skipped（2871）。

## 4. 结果
- 选牌 sheet 现在是语义完整的模态对话框：读屏可感知模态，键盘焦点打开即进入手牌、关闭即归还，
  选牌建议作为 polite 实时区播报。业务 handler、视觉效果与 t312/t361 既有行为不变（相关用例全绿）。

## 5. 遗留风险
- 未实现 Tab 焦点陷阱（`aria-modal` 语义上承诺背景不可达，但 Tab 仍可能逃逸到背景）。图例/时间线抽屉各有自己的陷阱实现，
  选牌内可聚焦元素数量少且顺序自然，本次按最小改动未抽通用陷阱；后续可统一抽一个 `trapTabIn(root, e)` 供三处复用。
- 若选牌结束后直接进入结算（胜利），暂停按钮已隐藏，焦点退回会落到 body；结算面板的焦点管理不在本任务范围。
- jsdom 事件级验证，未做真实浏览器/读屏器实测（与 t378/t379 同一遗留口径）。
