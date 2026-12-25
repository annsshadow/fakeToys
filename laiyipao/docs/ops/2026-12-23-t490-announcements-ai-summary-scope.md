# t490：announcements 筛选后 AI 摘要口径矛盾（t482-3）

## 1. 问题

公告页「AI 公告摘要」的「本月更新 N 条」取筛选/搜索后的 `groupedByMonth[0][1].length`，而「最新」取自未过滤的 `items[0]`；点「近 7 天」或搜索只剩旧月份/零命中时，摘要出现「本月更新 2/1/0 条，最新：十二月最新公告」这类自相矛盾结论。

## 2. 依据

- `laiyipao/miniapp/src/subPackages/extra/pages/announcements/announcements.vue:213-220`（改前）：`monthGroup = groupedByMonth.value[0]`、`latest = items.value[0]`；`:152-161` `groupedByMonth` 基于 `filteredItems`；`:164-177` `filteredItems` 叠加时间筛选与关键词。
- `laiyipao/miniapp/src/styles/r5H5Pages.contract.test.ts:15-19`：契约要求 `r5AiAnn` 计算块引用 `items.value|groupedByMonth.value`，且依据行固定为「公告列表 · 近 30 天」，故保留依据文案、仅统一结论口径。
- 既有 `announcements_month_group.test.ts` / `announcements_load_retry.test.ts` / `announcements_page_feature.test.ts` 未覆盖筛选后 AI 摘要。

## 3. 改动

- `laiyipao/miniapp/src/subPackages/extra/pages/announcements/announcements.vue`：`r5AiAnn` 改为按未过滤 `items.value` 计算当前本地月份（`monthKey(new Date().toISOString())`）的公告数，最新标题仍取 `items.value[0]`；摘要不随筛选/搜索变化，避免两套口径混用。
- `laiyipao/miniapp/src/subPackages/extra/pages/announcements/announcements_ai_summary_scope.test.ts`：新增 2 个 RED→GREEN 用例，固定系统时间 2026-12-23（Asia/Shanghai）与四条跨月公告，分别验证「近 7 天」筛选与「仅命中旧月 / 零命中」搜索后仍为「本月更新 3 条，最新：十二月最新公告」。

## 4. 验证

- RED（改前）：`pnpm vitest run src/subPackages/extra/pages/announcements/announcements_ai_summary_scope.test.ts` → **2 failed (2)**，实际分别为「本月更新 2 条」与「本月更新 1 条」。
- GREEN（改后）：定向 5 文件（含 `laiyipao/miniapp/src/styles/r5H5Pages.contract.test.ts`）**21 passed (21)**。
- 门禁：`pnpm type-check`、`pnpm run lint`、`pnpm run a11y:check`（OK · 7 WCAG 2.2 AA rules · 3 fixed scenes）通过。
- 全量：`pnpm test` → **325 文件通过 | 1 跳过（326）；2899 用例通过 | 2 跳过（2901）**。
- 分组提交：`cda3c2632`（test）、`1a902a384`（fix），均仅含 laiyipao/ 路径。

## 5. 遗留风险

- 依据行仍为「公告列表 · 近 30 天」（由 `r5H5Pages.contract.test.ts` 锁定），而结论中的「本月」为自然月；近 30 天与本月在非月初并不完全重合，后续若允许调整契约可一并改为「本月」或把结论改为「近 30 天更新」。
- 未做真机视觉走查；判定以 jsdom 组件测试与静态契约为准。
