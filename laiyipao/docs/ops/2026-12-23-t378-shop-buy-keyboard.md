# t378 商城购买链接键盘可达修复

- 日期：2026-12-23
- 任务：t378（来源：t377 只读盘点候选 1）
- 范围：仅 `laiyipao/miniapp/`（未触碰 server / oa4rust / augmentor）

## 1. 问题与证据

- `laiyipao/miniapp/src/subPackages/extra/pages/shop/shop.vue:140-145` 的购买入口是
  `<text class="link" @click="doBuy(it)">购买</text>`：无 `role` / `tabindex` / `@keydown`，
  键盘 Tab 不可达，违反 WCAG 2.1.1（Keyboard）。商城是 `revive_token` / `mastery_reset` /
  `gem_wash_token` 的唯一发放途径，键盘用户完全无法消费。
- `laiyipao/miniapp/src/styles/r99LinkKeyboard.contract.test.ts:92-100` 当时把 shop 购买与
  mastery 重铸列为「禁用态保持无 role」的本轮排除项。该断言是批次范围声明，不是永久禁止
  键盘可达；售罄禁用语义应由 `aria-disabled` 表达，而不是靠「不可聚焦」。
- 同页已有正面范式：钱包重试 `shop.vue:28-35`、空态重载 `shop.vue:165` 都是
  `role="button" tabindex="0"` + `@keydown.enter` / `@keydown.space.prevent`（R60/R95/R96）。

## 2. 改动

- `shop.vue:140-149`：购买链接补
  `role="button"`、`tabindex="0"`、`:aria-disabled="soldOut(it) ? 'true' : 'false'"`、
  `:aria-label="soldOut(it) ? \`${it.name} 已售罄\` : \`购买 ${it.name}\`"`、
  `@keydown.enter="doBuy(it)"`、`@keydown.space.prevent="doBuy(it)"`。
  `doBuy` 的 `buyingId` / `soldOut` 守卫、视觉 class 与文案均未改（业务逻辑与视觉零改）。
- `shop.test.ts`：新增 describe「购买链接键盘可达（t378）」4 个用例：
  ① 购买/售罄链接的 `role`、`tabindex`、`aria-disabled`、`aria-label` 均正确；
  ② Enter 购买成功（`buyItem(9)` + 「购买成功」toast）；
  ③ Space 与 Enter 同语义；④ 售罄链接按 Enter / Space 不发请求。
- `r99LinkKeyboard.contract.test.ts:92-101`：shop 从「保持无 role」排除改为正向断言
  （role / tabindex / 动态 aria-label / 动态 aria-disabled / keydown.enter /
  keydown.space.prevent / 原 `@click` 保留），mastery 一行保留（属 t379 范围），
  注释说明「本轮排除」非永久排除、`aria-disabled` 保持禁用语义。

## 3. 验证

- RED（先失败）：改 `shop.vue` 前运行 `shop.test.ts` → `3 failed | 13 passed`：
  属性断言、Enter、Space 失败；售罄用例在旧代码上同样不发请求而通过（预期，旧代码只有点击路径）。
- GREEN：
  - `cd laiyipao/miniapp && pnpm vitest run src/subPackages/extra/pages/shop src/styles/r99LinkKeyboard.contract.test.ts`
    → 7 files passed，46 tests passed。
  - `cd laiyipao/miniapp && pnpm type-check && pnpm lint && pnpm a11y:check`
    → 全部通过；`[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`。

## 4. 依据

- WCAG 2.2 AA 2.1.1（Keyboard）与 2.4.7（Focus Visible）。
- 项目既有惯例：R60 role=button 四件套、R95 / R96 裸 view CTA 修复模式。
- `doBuy` 已含售罄与在途守卫（`shop.vue:429-431`），键盘路径不引入新业务分支。

## 5. 遗留风险

- mastery 重铸 / 专精节点键盘不可达仍被 r99 / r100 / R574 排除 → t377 候选 2（t379）。
- battle 选牌模态焦点与播报缺口 → t377 候选 3（t380）。
- `aria-disabled="true"` 的元素仍可聚焦并收到 keydown，但 `doBuy` 首行守卫直接 return，
  已有「点击不发请求」测试覆盖，无重复扣费风险。
- 本次为 jsdom 事件级验证，未在真实浏览器做键盘导航实测；`.link` 的焦点环依赖
  `common.css:919-931` 的全局 `:focus-visible` 样式。
