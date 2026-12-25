# t432：商城购买确认框 Enter 即成交（二次确认修复）

## 1. 问题

t429 候选 3：`shop.vue` 的购买确认用 `uni.showModal({ confirmText: '购买' })`，平台弹层把 Enter 映射到确认按钮。t393 只吞掉「打开弹层的那一次 keyup」，弹层打开后用户再按一次 Enter 就直接扣币成交；键盘连按/按住回车时尤其容易误购。

## 2. 依据

- t429 判据：对话框打开后按 Enter 不立即扣币购买。
- 任务允许的最小修法：「默认取消 / 主按钮改取消 / 二次确认」。选择**二次确认**：保留 [取消] / [购买] 的自然语义，不把「购买」放到平台 cancel 按钮上——反转语义时，遮罩点击 / ESC 等取消路径会被误当成购买，风险更大。
- 守卫继续沿用 R265 的约定：`buyingId` 在弹层之前置位，覆盖两次确认的整个在途期。

## 3. 改动

- `laiyipao/miniapp/src/subPackages/extra/pages/shop/shop.vue`（doBuy）：
  - 抽出 `ask(title, content, confirmText, cancelText)`：`showModal` 的 success/fail 统一归一成布尔值，弹层关闭后清理 t393 的 keyup 监听。
  - 第一次确认：`确认购买` / `购买「X」？将花费 Y。（限额提示）`，按钮 [继续] [取消]。
  - 第二次确认：`确认支付` / `再确认一次：花 Y 购买「X」？`，按钮 [确认购买] [放弃]。
  - 只有第二次确认后才会 `await api.buyItem`；任一次取消都复位 `buyingId`。
- 测试：
  - `shop.test.ts` 新增「购买二次确认（t432）」两条：第一次确认只推进到「确认支付」、第二次才成交；任一次取消都不成交且守卫复位可再次发起。
  - `shop.test.ts` 的 t393 用例按新流程扩展：第二次 Enter 只打开第二次确认，第三次才成交。
  - `shop_buy_modal_guard.test.ts`：在途守卫用例适配两次确认（第一次确认后不得成交，第二次确认后只发一笔）。

## 4. 验证

- RED（改前）：`pnpm -s test src/subPackages/extra/pages/shop/shop.test.ts` → **3 failed | 16 passed (19)**，失败断言：`t432 第一次确认不得成交: expected "vi.fn()" to not be called at all, but actually been called 1 times`、`expected '购买' to be '继续'`、`expected 1 to be 2`。
- GREEN（改后）：同一命令 → **19 passed (19)**；`shop_buy_modal_guard.test.ts` → 2 passed。
- 定向集：`pnpm -s test src/subPackages/extra/pages/shop src/pages/r99LinkKeyboard.contract.test.ts src/pages/r100ClickableView.contract.test.ts` → **6 文件 / 25 用例通过**。
- 全量：`pnpm -s test` → **324 文件通过 | 1 跳过（325）；2879 用例通过 | 2 跳过（2881）**。
- 门禁：`pnpm type-check`、`pnpm lint`、`pnpm a11y:check`（`[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`）全部通过。

## 5. 遗留风险

- 验证基于 jsdom + showModal mock：断言的是「两次确认的状态机」，真实平台弹层的 Enter/焦点行为未在真机复测；H5 与小程序原生的弹层按键语义可能不同。
- 两次确认后仍会成交（Enter Enter），这是「防误触」而非「绝对禁止」；如需更强约束需换自定义确认 UI。
- 弹层内焦点顺序由平台控制，本页未做焦点陷阱。
