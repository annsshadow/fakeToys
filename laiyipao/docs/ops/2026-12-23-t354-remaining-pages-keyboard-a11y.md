# t354：laiyipao 其余页面裸 @click 键盘可达全站专项（续 t347）

- 任务：t354
- 目录：laiyipao/miniapp

## 1. 问题

t347 修完「我的页」后，全站仍有非原生元素（view/text）只有 `@click`、没有 `role`/`tabindex`/键盘处理，
键盘与读屏用户完全无法触达或触发。全站扫描（28 个 `.vue`，排除已修的 me.vue）后，真正缺口 5 处：

| 页面 | 位置 | 后果 |
| --- | --- | --- |
| bag.vue | :94-98 出战槽「移除」 | 键盘无法移除出战技能 |
| bag.vue | :298-306 装备「装备」 | 键盘无法穿戴装备 |
| bag.vue | :307-315 装备「卸下」 | 键盘无法卸下装备 |
| login.vue | :63-71 口令显隐 | 键盘/读屏无法切换口令显隐（无 aria-pressed） |
| login.vue | :85-92 登录按钮 | 按钮不可 Tab 到达；读屏只读到一个无角色的 view（口令框有 @confirm 是唯一回车入口） |

不列入本轮（扫描命中但非真缺口 / 已被既有契约锁定）：

- mastery.vue 重铸与专精节点、shop.vue 购买链接：分别被 `r99LinkKeyboard`、`r100ClickableView`、
  `R574.masteryKeyboardA11y` 的**排除项**契约锁定（三态视觉与权威单入口语义），改动需重写三份既有契约，
  超出「最小修复」范围；建议后续按 R 系列单独评估。
- enemies.vue 反应名：同页 `.resist-toggle` 已有键盘等价入口，避免双 Tab 停靠。
- 遮罩层 `@click=close*`：所在容器已有 `role="dialog"` + `@keydown.esc/.tab` 焦点陷阱，属对话框背景点击。

## 2. 依据

- 自写扫描脚本（引号感知的标签解析）逐个 `.vue` 统计带 `@click` 的 `<view>/<text>` 是否缺
  role/tabindex/keydown：bag 3 处、login 2 处，其余页面全部已具备（或属上述排除项）。
- 既有范式：R561–R578 统一为「就地 role=button + tabindex=0 + 语义化 aria-label +
  `@keydown.enter`/`@keydown.space.prevent` 复用原 handler，业务逻辑零改」。
- 5 个 handler 均自带在途/状态守卫：`clearSlot`（`presetWriteBusy`）、`equip`/`unequip`
  （`equipping`/`presetWriteBusy`）、`submit`（`submitting`）、口令显隐为纯前端翻转，键盘与点击同路径安全。

## 3. 改动

`laiyipao/miniapp/src/pages/bag/bag.vue`（3 处，纯模板属性，handler 未改）：

- 出战槽「移除」：`role="button" tabindex="0" aria-label="移除该出战技能"` + Enter/Space 复用 `clearSlot(i - 1)`。
- 「装备」/「卸下」：`role="button" tabindex="0" :aria-disabled="equipping"`
  + `:aria-label="'装备 ' + e.name"` / `'卸下 ' + e.name` + Enter/Space 复用 `equip/unequip(e.id)`。

`laiyipao/miniapp/src/pages/login/login.vue`（2 处，纯模板属性，handler 未改）：

- 口令显隐：`role="button" tabindex="0" :aria-pressed="showPassword"`
  + 动态 `:aria-label`（隐藏口令/显示口令）+ Enter/Space 复用同一翻转表达式。
- 登录按钮：`role="button" tabindex="0"` + `:aria-disabled`（与视觉 `btn-dim` 同表达式）
  + 动态 `:aria-label`（登录/登录中）+ Enter/Space 复用 `submit`。

新增测试：

- `laiyipao/miniapp/src/pages/R579.remainingPagesKeyboardA11y.contract.test.ts`：
  5 处逐一契约（role/tabindex/aria-label/aria 状态/keydown 与 click 同 handler）；
  bag/login 全页兜底（任何 `<view>/<text>` 带 `@click` 必须有 role+tabindex）；防分叉（keydown handler 必须同时是某个 @click handler）。
- `laiyipao/miniapp/src/pages/bag/bag.test.ts`：Enter 触发「移除」与点击同路径（保存 [0,2,0,0]）。
- `laiyipao/miniapp/src/pages/login/login.test.ts`：Enter 切换口令显隐 + 空表单 Enter 只提示不发请求。

## 4. 验证

- RED（修复前）：`npx vitest run R579.contract bag.test.ts login.test.ts` → **8 failed / 51 passed**（契约 6 + 行为 2 全红）。
- GREEN（修复后）：同命令 → **59/59 passed**（3 个文件）。
- `npm run type-check`、`npm run lint`、`npm run a11y:check`（7 条 WCAG 2.2 AA 规则、3 个场景）全部通过。
- 全量 `npx vitest run`：**322 个测试文件通过 + 1 跳过（共 323）；2852 个用例通过 + 2 跳过（共 2854）**。

## 5. 遗留风险

- jsdom 只能证明结构与 handler 复用；真实读屏软件与 Tab 焦点顺序需真机外接键盘验证。
- 本仓只发布 H5（uni-app），未构建小程序端；小程序端的 role/tabindex 属性无副作用但也不提供键盘语义。
- mastery.vue（重铸/节点）与 shop.vue（购买链接）的键盘缺口仍在，因既有排除项契约未动；
  若要修复需先重新评估三份排除契约的原始理由（三态视觉、权威单入口）。
- `@keydown.space.prevent` 在 H5 阻止页面滚动；真机外接键盘的 Space 触发需实机确认。
