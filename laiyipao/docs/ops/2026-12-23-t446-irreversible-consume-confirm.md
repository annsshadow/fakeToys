# t446：三处不可逆消耗补二次确认（t438-②）

## 1. 问题

三处一次性、不可逆的消耗没有确认，误触即损失：

- `bag.vue` 熔炼：「熔炼」链接直接 `synthesizeSkills(a, b)`，吞掉两个已拥有的材料技能；
- `bag.vue` 洗练：「洗练」链接直接 `washGem(id)`，吞掉 1 张洗练券并重随词条；
- `mastery.vue` 重铸：「重铸」直接 `resetMastery()`，吞掉 1 个稀有重铸道具并清空全部已点亮节点。

Enter 键与点击共用同一个处理函数，键盘误触同样一步成交。

## 2. 依据

- t438-②：三处不可逆消耗补确认。
- 既有约定（`shop.vue` doBuy、`battle.vue` abandon）：**在途守卫必须在 showModal 之前置位**，否则弹窗待决期间连点会弹出多个确认框、重复消耗；取消/失败必须复位守卫。
- 平台弹层默认把 Enter 映射到确认按钮（t432 的教训），所以确认按钮只放「执行」，取消路径永远是 [取消]。

## 3. 改动

- `bag.vue`：
  - 新增 `confirmConsume(title, content, confirmText)`：`uni.showModal` 归一为 Promise<boolean>，success/fail 都收敛，取消/失败按 false；
  - `doWash`：券检查通过后先置 `washingId`/`presetWriteBusy`，再确认「确认洗练 · 洗练「X」？将消耗 1 张洗练券…」，取消直接 return（finally 复位）；
  - `doSynthesize`：材料检查通过后先置 `synthesizing`，再确认「确认熔炼 · A + B → C？两个材料技能会被消耗」，取消直接 return（finally 复位）。
- `mastery.vue`：`resetMastery` 在道具/节点检查通过后先置 `resetting`，再确认「确认重铸 · 清空全部 N 个已点亮节点并消耗 1 个重铸道具（点数不变）」，取消直接 return（finally 复位）。
- 测试：
  - `bag.test.ts` / `mastery.test.ts`：beforeEach 的 showModal 默认确认；新增「先确认、取消（含 Enter 路径）不发请求、确认后才发」「确认框待决期间连点只弹一次」用例；
  - 受影响的既有测试文件（`bag_synthesize_slot_sync`、`bag_upgrade_double_click`、`bag_wash_crosswrite_inflight`、`mastery_shared_write_guard`）补默认确认的 showModal mock。

## 4. 验证

- RED（改前）：`pnpm -s test src/pages/bag/bag.test.ts src/subPackages/extra/pages/mastery/mastery.test.ts` → **5 failed | 71 passed (76)**，5 条新用例全部失败（无确认弹窗、直接消耗）。
- RED（全量时暴露的连带失败）：4 个既有文件因 showModal 无人 resolve 而挂起，补默认确认后恢复。
- GREEN（改后）：同一命令 → **76 passed (76)**；全量 → **324 文件通过 | 1 跳过（325）；2885 用例通过 | 2 跳过（2887）**。
- 门禁：`pnpm type-check`、`pnpm lint`、`pnpm a11y:check`（`[a11y-gate] OK · 7 WCAG 2.2 AA rules · 3 fixed scenes`）全部通过。

## 5. 遗留风险

- 确认期间按钮显示「熔炼中…/处理中…/重铸中…」并按原逻辑置灰，与「在途」语义一致，但严格说是「待确认」而非「已在途」；未为此新增独立状态文案。
- 平台弹层内的焦点与按键行为由平台控制，未做自定义确认 UI；jsdom 测试验证的是状态机，不是真机弹层。
- 已有测试通过默认确认 mock 保持原语义；取消路径只在新增用例中覆盖。
