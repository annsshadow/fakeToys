# AttendanceApp / CalendarApp 状态组件迁移（t572）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 范围：`AttendanceApp.vue`、`CalendarApp.vue`、`StateComponents.contract.test.ts` + 本 note。

## 1. 先读契约（需要同步的断言清单）

| 契约 / 测试 | 钉住的东西 | 处置 |
|---|---|---|
| `R483.simulatedTableA11y.contract.test.ts:62` | `data-testid="attendance-empty-cta"` | **不动**该块（见 §2） |
| `R540.attendanceDetailColumns.contract.test.ts:130` | 同上 testid 的 DOM | **不动** |
| `CalendarApp.business.contract.test.ts:23` | `calendar-day-events`（当日日程面板） | 未涉及 |
| `CalendarApp.tdz.contract.test.ts:113` | `import './ListLoadError.vue'` 的 TDZ 顺序 | 保留该 import（见 §2） |
| `ListLoadError.a11y.contract.test.ts`、`adminPrimitives.contract.test.ts:34-41` | `ListLoadError` 是 40+ 视图共用的失败组件 | **保留**，不全仓替换 |
| `designTokens.ratchet.contract.test.ts:64` | `views/ListLoadError.vue` 的 px 基线 | 未改该文件 |

## 2. 迁移了什么（保留原文案与 retry，业务分支不动）

`AttendanceApp.vue`：
- `:143` `<p v-if="leaveError" class="state error-state" role="alert" data-testid="attendance-leave-error">{{ leaveError }}</p>`
  → `<AsyncState v-if="leaveError" :error="leaveError" :retryable="false" data-testid="attendance-leave-error" />`（原本无重试按钮，testid 保留）；
- `:176` `<div v-else-if="appeals.length===0" class="es-sm"><p>暂无请假申请</p></div>`
  → `<EmptyState v-else-if="appeals.length===0" title="暂无请假申请" />`。

`CalendarApp.vue`：
- `:169-174` 留言的加载/错误/空三态 →
  `<AsyncState v-if="messagesLoading || messagesError" :loading :error @retry="loadMessages" />`
  + `<EmptyState v-else-if="calMessages.length === 0" title="暂无留言。选中日历后可以写下第一条留言。" />`（错误态原按钮「重试」→ `@retry`，行为一致）。

两个文件都新增 `import { AsyncState, EmptyState } from '@oa4rust/ui'`。

## 3. 有意未迁（理由）

- `attendance-empty-cta` 块（考勤记录空态带「刷新记录」按钮）：被 R483/R540 逐字钉住，且是带操作的 CTA，不是纯状态展示；迁到 EmptyState 会改契约与 DOM 结构。
- `ListLoadError` 驱动的错误块：它是 40+ 视图共用的组件（有自己的 a11y 契约），只替换两个页面反而制造两套错误态。
- CSS 一处未删：`es-sm` 仍有 3 处模板引用、`cll-error` 仍有 2 处引用 + 1 处定义（实测），删了会坏。

## 4. 契约测试（逐字）

`StateComponents.contract.test.ts` 新增 t572 一条：

- `AttendanceApp` 必须含 `<AsyncState v-if="leaveError"`；
- 必须含 `<EmptyState v-else-if="appeals.length===0" title="暂无请假申请" />`；
- `CalendarApp` 必须含 `<AsyncState`；
- 必须含 `<EmptyState v-else-if="calMessages.length === 0" title="暂无留言。选中日历后可以写下第一条留言。" />`。

## 5. 注入反证

把留言空态改回原 `<div class="empty-events">`：

```
基线 7 passed
Tests  1 failed | 6 passed (7)   INJECTED=1
还原后 SHA256 前后一致（sha256_equal=True），7 passed   RESTORED=0
```

## 6. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `pnpm exec vitest run`（全量） | 0 | 358 files / 2669 tests passed |
| `pnpm typecheck` | 0 | 全包通过 |
| `pnpm --filter @oa4rust/desktop build` | 0 | built in 1.23s |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |
