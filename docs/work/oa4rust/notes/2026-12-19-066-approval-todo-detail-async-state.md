# 状态组件统一下一批：ApprovalTodo / ApprovalTaskDetail（t567）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 范围：`ApprovalTodo.vue`、`ApprovalTaskDetail.vue`、`StateComponents.contract.test.ts` + 本 note。

## 1. 迁移

### ApprovalTodo.vue
- 四态链（加载/错误/空/列表）→ `<AsyncState :loading="query.isLoading.value" :error="loadError" @retry="reload">` + `<EmptyState v-if="!visibleItems.length" title="没有符合条件的待办任务" />` + `<ul v-else>`。
- 新增 `loadError` computed，原文案保留：`加载失败: <message>`；重试仍走 `reload`。
- 删除 `.state` / `.error-state` 两段重复 CSS。

### ApprovalTaskDetail.vue
- 主加载/错误块（`:14-18`）→ `<AsyncState v-if="loadError || query.isLoading.value" :loading :error @retry="reload" />`（其余内容保持原 `v-else` 结构，没有动大段模板）。
- 表单加载/错误（`:53-54`）→ `<AsyncState v-if="formLoading || formError" :loading="formLoading" :error="formError" :retryable="false" />`（原本无重试按钮）。
- 表单空态段落 **有意保留原文** `<p v-else class="state">该任务暂无结构化表单字段，审批动作仍可提交处理意见。</p>`：R538 / R547 两支契约逐字钉住这句，改成 EmptyState 会改契约（不是本单目标）。
- 该页其余 `class="state"` 用法（附件错误/空、流转记录空、actionError、blocked-note、成功提示）不在本单点名范围，未动，故 `.state` CSS 保留。

## 2. 契约测试

`StateComponents.contract.test.ts` 新增一条：ApprovalTodo 必须含 `<AsyncState`、`<EmptyState`，且不得再含 `.state {`；ApprovalTaskDetail 必须含 `<AsyncState`。

全量 vitest：**358 files / 2668 tests passed**（迁移过程中 R538/R547 曾红，因空态文案被改；已按上面「保留原文」收口）。

## 3. 注入反证

把 ApprovalTodo 的 AsyncState 改回手写 `<div ... class="state">加载中...</div>`：

```
before 26B5B94F7C244147BA29695CC146F9101DBF836E5BA5A9407613A1139FF611EC
FAIL StateComponents.contract.test.ts > ApprovalTodo / ApprovalTaskDetail 用共享 AsyncState（t567）
Tests  1 failed | 5 passed (6)     INJECTED=1
after  26B5B94F7C244147BA29695CC146F9101DBF836E5BA5A9407613A1139FF611EC
sha256_equal=True；还原后全绿   RESTORED=0
```

## 4. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `pnpm exec vitest run`（全量） | 0 | 358 files / 2668 tests passed |
| `pnpm typecheck` | 0 | 全包通过 |
| `pnpm --filter @oa4rust/desktop build` | 0 | built in 1.07s |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 5. 未做

- `CalendarApp` / `AttendanceApp` 的空态迁移（note 065 §1 已列，本轮只做点名的两页）。
- ApprovalTaskDetail 其余手写状态（附件、流转、动作错误）与像素级视觉对比。
