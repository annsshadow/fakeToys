# 状态组件统一收尾：ApprovalTaskDetail 其余位点（t570）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 范围：`ApprovalTaskDetail.vue`、`StateComponents.contract.test.ts` + 本 note。部分完成：AttendanceApp / CalendarApp 本轮未迁（理由见 §4）。

## 1. 迁移（ApprovalTaskDetail）

| 原 | 新 |
|---|---|
| `<p v-else-if="attachments.length === 0" class="state">暂无附件</p>` | `<EmptyState v-else-if="attachments.length === 0" title="暂无附件" />` |
| `<p v-if="flowLogs.length === 0" class="state">暂无流转记录</p>` | `<EmptyState v-if="flowLogs.length === 0" title="暂无流转记录" />` |
| `<p v-if="actionError" class="state error-state" role="alert">{{ actionError }}</p>` | `<AsyncState v-if="actionError" :error="actionError" :retryable="false" />` |

import 增加 `EmptyState`（AsyncState 已在前一批引入）。文案逐字保留（title 就是原文），retry 行为不变（actionError 原本无重试按钮，故 `retryable=false`）；业务分支未动。

## 2. 契约测试

`StateComponents.contract.test.ts` 的 t567 条目补两条**精确**断言：

- `<EmptyState v-else-if="attachments.length === 0" title="暂无附件" />`
- `<EmptyState v-if="flowLogs.length === 0" title="暂无流转记录" />`

（最初只断言「包含 `<EmptyState`」，注入时发现太弱：删掉其中一个仍然绿。已改成逐字断言。）

## 3. 注入反证

把流转空态改回 `<p class="state">`：

```
before CEE2F8DA0769ACFF78923BA1DCCD1B077DC01653FDD77CDAD5B3FB7B73BEA90A
Tests  1 failed | 5 passed (6)      INJECTED=1
after  CEE2F8DA0769ACFF78923BA1DCCD1B077DC01653FDD77CDAD5B3FB7B73BEA90A
sha256_equal=True；还原后全绿        RESTORED=0
```

## 4. 未完成：AttendanceApp / CalendarApp（如实记录）

- `AttendanceApp.vue` / `CalendarApp.vue` **都没有 import `@oa4rust/ui`**：它们用本地的 `ListLoadError.vue`（`AttendanceApp.vue:474`、`CalendarApp.vue:204`）与手写空态（`AttendanceApp.vue:143,147,176`、`CalendarApp.vue:111,150,169-174`）。
- 迁移需要新增 `AsyncState/EmptyState` 的包级 import，并替换被多支契约测试钉住的 class/文案（`es`、`es-sm`、`empty-events`、`cll-error` 等），改动面显著大于 ApprovalTaskDetail；本轮预算内只做了能保持全绿的这一页。

## 5. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `pnpm exec vitest run`（全量） | 0 | 358 files / 2668 tests passed |
| `pnpm typecheck` | 0 | 全包通过 |
| `pnpm --filter @oa4rust/desktop build` | 0 | built in 1.15s |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |
