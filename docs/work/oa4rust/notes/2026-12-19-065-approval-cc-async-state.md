# 状态组件统一：ApprovalCcView 迁移到 AsyncState/EmptyState（t563）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 范围：`oa4rust/frontend/apps/desktop/src/views/ApprovalCcView.vue` + `StateComponents.contract.test.ts` + `R29`/`R509` 契约同步 + 本 note。

## 1. 只读盘点（仍是手写状态块的页面，file:line）

| 页面 | 手写状态 |
|---|---|
| `ApprovalCcView.vue:15-17,42-44,39` | `cc-state`/`cc-error` 的加载/错误/空三态 + markError（**本轮已迁**） |
| `ApprovalTodo.vue:17-19` | `state`/`error-state` |
| `ContentChannelsView.vue:47-49` | `cc-state`/`cc-error` |
| `ApprovalTaskDetail.vue:14-18,53` | `state`/`error-state` |
| `CalendarApp.vue:111,150,169` | `empty-events` 手写空态 |
| `AttendanceApp.vue:143-147,176` | `es`/`es-sm` 手写空态 |
| `AccountManagementView.vue` | 已用 AsyncState/EmptyState（对照组） |

## 2. 本轮迁移（保持文案与 retry 行为）

`ApprovalCcView.vue`：
- 待阅：`<AsyncState :loading="query.isLoading.value" :error="loadError" @retry="reload">` + `<EmptyState v-if="!rows.length" title="暂无待阅记录" />` + `<ul v-else>`；
- 已办：同样换成 `doneQuery`/`doneLoadError`/`reloadDone` + EmptyState「暂无抄送已办记录」；
- 标记已读失败：`<AsyncState v-if="markError" :error="markError" :retryable="false" />`（原本就没有重试按钮）；
- 删除 `.cc-state` / `.cc-error` 两段重复 CSS。

## 3. 契约测试

- `StateComponents.contract.test.ts` 新增一条：ApprovalCcView 必须含 `<AsyncState`、`<EmptyState`，且不得含 `cc-state`。
- `R29` 第 5 条由「手写四态相邻链」改为断言 AsyncState 消费 `loading/error/@retry` + EmptyState + 正常态 `v-else`。
- `R509` 第 3 条对 markError 的断言改为 `<AsyncState v-if="markError"`。

## 4. 注入反证（字节级还原）

把待阅的 `<AsyncState ...>` 改回手写 `<p ... class="cc-state">加载中...</p>`：

```
before 3748D1AE3F634D225F4799866BAC1A7005DAF56306C0476F3F0AFC98C834FCE8
 FAIL R29.approvalCc.contract.test.ts > 8 空数组空态：listMyReads 返回 [] 显示暂无待阅记录且零 POST
 FAIL StateComponents.contract.test.ts > ApprovalCcView 用共享 AsyncState/EmptyState 且无手写状态 CSS（t563）
 Test Files  2 failed (2)   Tests  4 failed | 9 passed (13)   INJECTED=1
after  3748D1AE3F634D225F4799866BAC1A7005DAF56306C0476F3F0AFC98C834FCE8
sha256_equal=True；还原后全绿   RESTORED=0
```

## 5. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `pnpm exec vitest run`（全量） | 0 | 358 files / 2667 tests passed |
| `pnpm typecheck` | 0 | 全包通过 |
| `pnpm --filter @oa4rust/desktop build` | 0 | built in 1.17s |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 6. 未做

- §1 里其余页面（ApprovalTodo、ContentChannelsView、ApprovalTaskDetail、CalendarApp、AttendanceApp）未迁，留给后续轮次。
- 未做像素级视觉对比。
