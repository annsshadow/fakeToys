# t379 mastery 重铸与专精节点键盘可达修复

- 日期：2026-12-23
- 任务：t379（来源：t377 只读盘点候选 2；attempt 2 `75a28fe7-da50-4e82-93a9-5fc6a7680c63`）
- 范围：仅 `laiyipao/`（未触碰 server / oa4rust / augmentor）

## 1. 问题与证据

- `laiyipao/miniapp/src/subPackages/extra/pages/mastery/mastery.vue:66-79`（原 `:67-69`）重铸入口与
  `:155-171`（原 `:152-159`）`nodesInLayer(layer)` 专精节点均为裸 `@click` 伪按钮：无 `role`、
  `tabindex`、`@keydown`，键盘 Tab 完全不可达（WCAG 2.1.1）。重铸是点错专精方向后唯一的改向途径，
  键盘用户无法消费 `mastery_reset` 道具，也无法点亮任何专精节点。
- 三份契约曾把这两处列为「本轮排除」：
  `laiyipao/miniapp/src/styles/r99LinkKeyboard.contract.test.ts:92-97`、
  `laiyipao/miniapp/src/styles/r100ClickableView.contract.test.ts:99-107`、
  `laiyipao/miniapp/src/pages/R574.masteryKeyboardA11y.contract.test.ts:46-54,69-77`。
  这些是批次范围声明而非永久禁止键盘可达；队长已确认可在视觉三态与 handler 零改前提下同步解除。
- 同页正面范式已存在：家族页签 `mastery.vue:82-93`、AI 推荐 CTA `:36`、空态重载 `:42` 均为
  `role="button" tabindex="0"` + `@keydown.enter` / `@keydown.space.prevent`（R120/R109/R574）。

## 2. 改动

- `mastery.vue:66-79`：重铸 `<text>` 就地补 `role="button"`、`tabindex="0"`、
  `:aria-disabled="resetting || selected.length === 0 || resetTokens <= 0 ? 'true' : 'false'"`、
  `:aria-label="\`重铸专精，重铸道具 ${resetTokens}，已点亮 ${selected.length} 个节点\`"`、
  `@keydown.enter="resetMastery"`、`@keydown.space.prevent="resetMastery"`。
- `mastery.vue:155-171`：专精节点 `<view>` 就地补 `role="button"`、`tabindex="0"`、
  `:aria-disabled="selected.includes(n.id) || isLocked(n) || allocBusy || resetting ? 'true' : 'false'"`、
  `:aria-label="\`${n.name} ${selected.includes(n.id) ? '已点亮' : isLocked(n) ? '未解锁' : '可选'} +${n.value}\`"`、
  `@keydown.enter="toggle(n)"`、`@keydown.space.prevent="toggle(n)"`。
- 业务 handler（`resetMastery` / `toggle` / `isLocked` / `load`）与 CSS / 视觉三态 class、文案、
  原 `@click` 均零改；禁用语义由 `aria-disabled` 表达，键盘路径复用同一守卫链。
- `mastery.test.ts`：新增 6 个键盘行为用例（节点三态属性、Enter/Space 点亮、锁定/已点亮不发请求、
  重铸三态属性与禁用态 Enter/Space 不发请求、Enter 重铸成功提示、Space 重铸服务端错误提示）。
- 三份排除契约同步改为正向断言（r99:92-111、r100:99-113、R574:46-54,69-77），
  并注明「本轮排除」非永久禁止、`aria-disabled` 保持禁用语义、视觉三态与 handler 零改；
  r100 中 `enemies .rxn-name` 防双入口、R574 其余守卫用例、r101 选择态不补 `aria-expanded`
  等其他排除项保持不变。

## 3. 验证

- RED（改源码前）：`cd laiyipao/miniapp && pnpm vitest run src/subPackages/extra/pages/mastery/mastery.test.ts`
  → `6 failed | 19 passed (25)`：属性缺失、Enter/Space 未触发 toggle/resetMastery、守卫提示未出现。
- GREEN：
  - `cd laiyipao/miniapp && pnpm vitest run src/subPackages/extra/pages/mastery/mastery.test.ts`
    → `25 passed (25)`。
  - `cd laiyipao/miniapp && pnpm vitest run src/subPackages/extra/pages/mastery src/styles src/pages/R574.masteryKeyboardA11y.contract.test.ts`
    → `66 files passed, 601 tests passed`。
  - `cd laiyipao/miniapp && pnpm vitest run --reporter=dot`（全量）
    → `323 passed | 1 skipped (324 files)`，`2869 passed | 2 skipped (2871 tests)`，exit 0。
  - `cd laiyipao/miniapp && pnpm type-check && pnpm lint && pnpm a11y:check`
    → 全通过；`[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`。

## 4. 依据

- WCAG 2.2 AA 2.1.1（Keyboard）、2.4.7（Focus Visible）：`common.css:919-931` 的全局
  `[role="button"]:focus-visible` 双环焦点样式自动覆盖本次新增的可聚焦伪按钮。
- 项目先例：t378 `shop.vue:140-149` 购买链接键盘可达（同批 t377 候选 1）、R574 家族页签、
  R120 筛选 chip、R100 可点交互行。
- 禁用节点保持可聚焦并由 `aria-disabled="true"` 表达状态：原 `toggle` / `resetMastery`
  的首行守卫与 toast 分支不变，键盘与鼠标走完全同一条业务链，无重复请求或绕过风险。

## 5. 遗留风险

- 本次为 jsdom 事件级验证，未在真实浏览器做 Tab/Enter/Space 实测；焦点环依赖
  `common.css:919-931` 全局 `:focus-visible` 样式（t361 已审计无 `outline:none` 覆盖）。
- `aria-disabled="true"` 的节点与重铸入口仍可被聚焦并按 Enter/Space 收到原守卫 toast
  （与 t378 商城售罄链接一致）；若希望禁用态完全静默，需要另开任务调整业务 handler，
  本轮按要求保持 handler 零改。
- t377 候选 3（battle 选牌模态 role=dialog / 焦点闭环 / 播报）仍待 t380 处理。
