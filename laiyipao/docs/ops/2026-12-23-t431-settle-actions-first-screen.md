# t431：结算动作组首屏不可见 + HUD 限高未含 padding

- 任务：t431（attempt 2）
- 目录：laiyipao/miniapp

## 1. 问题

t429 只读巡检（HEAD cdfad37c4）在真实浏览器里量到两处：

- **动作组首屏不可见**：结算 sheet 内容很长（768×1024 下 `scrollHeight` 1894 > `clientHeight` 1023），动作组（战报/再来一局/下一关/终局/返回关卡等）排在「AI · 养成前后」长文之后，768×1024 下 7 个动作按钮 `inViewport` 全为 false；1264×771、390×844 也各有 2 个动作要滚动才看得到。结算是终局结论页，动作是唯一出口，玩家必须先猜「下面还有按钮」。
- **HUD 限高未含 padding**：`.overlay-top` 声明 `max-height: min(36vh, 240px)`（`battle.vue:3193-3213`），默认 `content-box`，padding 不计入限高；768×1024 实测外框高 269.7px > 240。

## 2. 依据

- 同文件已有同类做法：`.overlay-top > .hud-row-controls { position: sticky; bottom: 0 }`（`battle.vue:3224-3228`），注释即「两行都留在文档流里，只做 sticky，不覆盖画布」。动作栏沿用同一模式：sticky 但不脱离文档流，滚到底自然归位。
- 主动作只移动、不复制（避免同一操作出现两份可聚焦元素）。
- jsdom 没有布局，所以契约层锁「规则」：sticky 规则存在、主动作在 sticky 栏内且各一份、长文排在战报之后、HUD 限高是 border-box；真实首屏可见性与外框高度交给浏览器探针。

## 3. 改动

- `laiyipao/miniapp/src/pages/battle/battle.vue`：
  - 把「再来一局」「返回关卡」从动作列表移入 `.sheet-actions-sticky`（sheet 末尾，仍在文档流里）；
  - 新增 `.sheet-actions-sticky { position: sticky; bottom: 0; z-index: 3; display: flex; gap; background; border-top }`，按钮 `flex: 1` 并排；
  - `.overlay-top` 增加 `box-sizing: border-box`，限高 240px 含 padding；
  - 「AI · 养成前后」长文与卡片反馈移到动作组之后（战报/时间线仍先于长文）。
- `laiyipao/miniapp/src/pages/battle/battle_t431_settle_actions_first.contract.test.ts`（新增）：4 条契约——主动作在 sticky 栏内且 `retryLevel` 全局一份、`backToStage` 栏内一份；sticky 规则含 `position: sticky` 与 `bottom: 0`；`r10-growth` 在「查看本局战报」之后；`.overlay-top` 为 border-box。

## 4. 验证

- 契约 RED（仅完成重排 + box-sizing、尚未 sticky 时）：`npx vitest run src/pages/battle/battle_t431_settle_actions_first.contract.test.ts` → **2 failed (2)**（动作在长文之前、HUD 非 border-box），exit 0。
- 契约 GREEN（最终）：同命令 → **4 passed (4)**。
- 反证：把 `.sheet-actions-sticky` 的 `position: sticky` 改成 `static` → **1 failed | 3 passed**（`expected '.sheet-actions-sticky {' to match /position\s*:\s*sticky/`）；恢复后 **4 passed**。
- 定向回归：`npx vitest run src/pages/battle` → **25 文件 / 344 用例通过**，exit 0。
- 门禁（全部 exit 0）：`type-check`、`type-check:test`、`lint`、`a11y:check`（`[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`）。
- 真实浏览器（隔离快照 + 真后端，完整游玩到结算）：
  - 768×1024：`再来一局` 878.7–970.8、`返回关卡` 878.7–968.8，二者 `inViewport=true`（修复前 7/7 均 false）；`.overlay-top` 外框高 **240**；「再来一局」点击后重开流程正常。
  - 390×844：7/7 动作 `inViewport=true`，sticky 栏 769.2–817；`.overlay-top` 外框高 **240**。
  - 反证（同视口、撤 sticky 前的旧版本）：768×1024 下 `再来一局` top 1008.6、bottom 1100.7，`inViewport=false`。

## 5. 遗留风险

- sticky 只在 H5/Chromium 验证；微信小程序真机未测（同文件已有 sticky 用法，风险与既有 HUD 控制行一致）。
- 768×1024 下「分享/下一关/终局」仍需滚动（sticky 只保主动作），这是有意取舍。
- 1264×771 在最终 sticky 版本未重跑（改动只增不减可见性，且 768/390 已覆盖极矮与极窄两端）；真读屏器未测。
