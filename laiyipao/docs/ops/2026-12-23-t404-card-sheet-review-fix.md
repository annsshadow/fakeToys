# t404 修复 t399 验收发现：选牌 sheet 多余 > 文本与失效焦点回退无覆盖

## 1. 背景与依据
- t399 独立验收 t380 判 needs_revision，指出两条：
  - F1（medium）：`battle.vue` 选牌 sheet 标签写成 `aria-label="选牌：这一波给你 3 张卡">>`，DOM 实测渲染出可见 `> ` 文本。
  - F2（low）：`watch(showCards)` 关闭分支的「原焦点已脱离文档 → 退回暂停按钮」没有用例覆盖，删除该分支后原三用例仍全绿。
- 本次只修这两条，保留 t380 的 dialog/aria-modal/aria-label、打开聚焦首张手牌、关闭归还原焦点、`role=status`/`aria-live=polite`/`aria-atomic`。

## 2. 改动
- `battle.vue`：删掉选牌 sheet 标签末尾多余的 `>`；`battle.test.ts`：
  - 在「选牌 sheet 具 dialog 语义」用例中补 `aria-label` 精确断言与 `sheet.text()` 不含 `>` 的文本断言（F1）。
  - 新增「t404 F2 打开前元素已脱离文档时，选牌关闭退回暂停按钮」用例：打开前聚焦一个临时 DOM 节点，进入选牌后移除该节点，关闭选牌时断言 `document.activeElement === .pause-btn`（F2）。

## 3. 验证
- F1 RED（修前）：`pnpm -s test src/pages/battle/battle.test.ts` → 1 failed（AssertionError: expected '> 这一波给你 3 张卡，点一张就装备上…' not to contain '>'），116 passed。
- F2 区分性变异探针：临时注释 `else focusViewRef(pauseBtnRef.value)` → 1 failed（AssertionError: 失效焦点须退回暂停按钮，不能掉到 body: expected `<body>…` to be `<view…>`）；恢复该行后全绿。证明新用例能捕获分支删除。
- GREEN：`pnpm -s test src/pages/battle/battle.test.ts` → 117 passed；`pnpm type-check`、`pnpm lint`、`pnpm a11y:check`（7 WCAG 2.2 AA rules · 3 fixed scenes）全过。

## 4. 结果
- 选牌 sheet 不再渲染多余 `>` 文本，dialog 语义与焦点闭环保持完整；F1/F2 均有可失败的针对性断言。

## 5. 遗留风险
- 与 t380 一致：未做 Tab 焦点陷阱，结算面板焦点管理未覆盖；jsdom 事件级验证，未做真实浏览器/读屏器实测。
