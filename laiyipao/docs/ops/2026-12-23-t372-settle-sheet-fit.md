# t372：laiyipao 战斗结算面板矮视口顶部裁切修复

- 任务：t372（attempt 2，重派自配额暂停）
- 目录：laiyipao/miniapp

## 1. 问题

t342 真实浏览器验收发现：1264×771 视口通关结算时，结算 sheet 高 856.4px、top=-85.4px、bottom=771px，且 `overflowY=hidden`、`maxHeight=none`，「通关」标题 top=-70.4px、`titleInViewport=false`，玩家既看不到结论也无法滚上去（证据：`C:/Users/user/AppData/Local/Temp/opencode/lyp-t342-verify/result-happy.json:867-912`）。

根因组合：

- `laiyipao/miniapp/src/pages/battle/battle.vue:3480-3489` `.sheet` 仅底部锚定（`position:absolute; bottom:0`），无 `max-height`；
- 结算面板分类 `class="sheet polish-surface polish-rise"`，`laiyipao/miniapp/src/styles/common.css:1812-1815` 的 `.polish-surface { overflow: hidden }` 把溢出裁掉，高于视口时顶部内容永久不可见；
- 原有 `.sheet` 可滚动规则（`battle.vue:3426`）只在 `@media (max-height: 480px)`（`:3388`）内，1264×771 这类常见矮视口覆盖不到；
- 页面容器 `.battle-page`（`battle.vue:2738-2747`）为 `height:100vh; overflow:hidden`，无法靠页面滚动补救。

## 2. 依据

- 结算面板需要「任意视口都能读完整结论并可操作动作」，不能只在 ≤480px 紧凑档可滚；
- 保留 `polish-surface` 类（t448 `polish.contract.test.ts` 锁定该类不得删），用更高优先级的 `.sheet.polish-surface` 覆盖 `overflow` 并显式限高；
- `box-sizing: border-box` + `max-height: 100%` 保证 padding 计入高度、`bottom:0` 对齐视口底，内容超高时从视口顶部开始并纵向可滚；
- 不改 `bottom:0`、不删结算数值/动作/回放哈希语义，避免影响既有契约与 reducedMotion 行为。

## 3. 改动

- `laiyipao/miniapp/src/pages/battle/battle.vue:3491-3499`：新增 `.sheet.polish-surface { box-sizing: border-box; max-height: 100%; overflow-y: auto; -webkit-overflow-scrolling: touch; }`（含 t372 注释）。
- `laiyipao/miniapp/src/pages/battle/battle_t372_settle_sheet_fit.contract.test.ts`：新增 4 条契约用例——保留 `polish-surface` 类、任意视口（剔除 `max-height:480px` 紧凑块）下 `.sheet.polish-surface` 的 `box-sizing/max-height/overflow-y`、`.sheet` 保持 `bottom:0`、结算动作与数值语义保留。

## 4. 验证

- RED（修复前）：`pnpm --dir laiyipao/miniapp test src/pages/battle/battle_t372_settle_sheet_fit.contract.test.ts` → **1 failed | 3 passed (4)**，失败：`.sheet.polish-surface` 规则缺失。
- GREEN（修复后）：同命令 → **4 passed (4)**，exit 0。
- 定向：`pnpm --dir laiyipao/miniapp test src/pages/battle src/styles/polish.contract.test.ts` → **25 文件 / 354 用例通过**，exit 0。
- 静态门禁（全部 exit 0）：`type-check`、`type-check:test`、`lint`、`a11y:check`（`[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`）。
- 全量 `pnpm --dir laiyipao/miniapp test`：**323 文件通过 + 1 跳过（共 324）；2859 用例通过 + 2 跳过（共 2861）**，exit 0。

## 5. 遗留风险

- 契约测试基于源码 CSS 断言，尚未在 1264×771 真机/浏览器复测滚动后的实际 `scrollTop`/标题坐标；建议后续可视化回归复用 t342 探针脚本复核。
- `max-height: 100%` 依赖 `.sheet` 的定位父容器有确定高度；若未来结算层脱离战场容器需同步检查父级约束。
- 超矮视口（≤480px）原有紧凑块仍优先，未改动其行为；无障碍读屏与键盘滚动体验需真机验证。
