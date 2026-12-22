# 桌面端 M-1..M-3 处理结果（M-2 复核不成立）+ M-4 取证

- 日期：2026-12-19
- 任务：t423（来源：t422 审计 `2026-12-19-027-desktop-page-usability-audit.md` 的 M 级清单）
- 范围：`oa4rust/frontend/apps/desktop/src/views/`（只改 M-1 / M-3）、本文件

## 1. 逐条结论

| 编号 | 结论 | 证据 |
|---|---|---|
| M-1 | **审计前提已过时，但仍做了一处最小改进** | 见 §2 |
| M-2 | **复核不成立，不改代码** | 见 §3 |
| M-3 | **真缺陷，已修** | 见 §4 |
| M-4 | 只取证：后端**有**分页参数，结论是「前端没用」而不是「不可修」 | 见 §5 |

## 2. M-1 待办卡计数（`WorkbenchToday.vue`）

复核：卡片早已按 `count → data.total → 根 total → 根 count` 四层取真值，取不到时 `total = null`，
模板渲染成占位「—」——**并不会把页长 20 冒充成总数**（审计 note 的这一句与代码不符）。

残留的真实问题：缺 `count` 时连「至少还有一页」的信息都丢了。最小改进：

```ts
const TODO_PAGE_SIZE = 20
function todoCardValue(state?: { rows: unknown[]; total: number | null }): number | string | null {
  if (!state) return null
  if (state.total !== null) return state.total
  return state.rows.length >= TODO_PAGE_SIZE ? `${TODO_PAGE_SIZE}+` : null
}
```

- 有 `count` → 真值；
- 缺 `count` 且整页满 → `20+`（只声明「至少一页」，不冒充精确值）；
- 其余 → `null`（「—」）。

测试 `WorkbenchToday.todoCount.contract.test.ts`（3 条，全过）：20 条无 count → `20+`；
3 条无 count → `—`；20 条且 count=57 → `57`。

**RED 原文**（把 `todoCardValue(...)` 临时换回 `total ?? null`）：

```
 × ①信封缺 count 且整页满（20 条）→ 显示 20+，不得冒充精确的 20
AssertionError: expected '—' to be '20+' // Object.is equality
      Tests  1 failed | 2 passed (3)
```

还原后 SHA256 一致（`A400B50A…A2002DD`）。

## 3. M-2 审核双击（`ContentReviewView.vue`）

复核结论：**不可复现，不是缺陷**。

- `confirmReview()` 在第一次点击时**同步**执行 `confirmOpen = false; pendingAction = null;`，
  第二次点击拿到的 `action` 已是 `null`，不会再调用 `review()`；
- 实测（jsdom，双击同一个「确认执行」节点）：PUT 只发 1 次；
- 即使把 `:busy` 绑定与早退守卫**同时**删掉，仍然只发 1 次（因为上面的同步清理）；
- `ConfirmDialog` 的 `busy` 在这个流程里也看不见（对话框在点击时立刻关闭）。

因此没有改代码（临时改动已全部还原，`ContentReviewView.vue` 与 HEAD 一致），也没有保留
「通过 busy 防双击」的测试——它在旧代码上同样通过，不具备可证伪性。

## 4. M-3 消息已读（`MessageCenterView.vue`）

复核：`openDetail` 每次点击都 `markRead`，包括**折叠**点击与**已读**行；且无 in-flight 去重。
连点「查看」两次（第一次展开、第二次折叠）会发两个重复 POST。

修法：

```ts
const markingRead = new Set<string>()
function openDetail(row: any): void {
  const key = String(row.id ?? expandedRowId.value)
  const opening = expandedRowId.value !== key
  expandedRowId.value = opening ? key : ''
  // 只在「展开 + 仍未读」时标记已读：折叠、已读行、在途请求都不再触发。
  if (opening && isUnread(row)) void markRead(row)
}
// markRead 内：if (markingRead.has(conversationId)) return；finally 里 delete
```

测试 `MessageCenterView.markReadDedup.contract.test.ts`：连点两次 → POST 1 次且
`{conversationId:'c1'}`；已读行点开 → 不请求；折叠 → 不请求。

**RED 原文**（用 HEAD 的旧实现跑同一测试）：

```
 × 同一会话在途时连点只发一次；已读行与折叠不触发
AssertionError: expected "vi.fn()" to be called 1 times, but got 2 times
      Tests  1 failed (1)
```

恢复实现后 `1 passed`，SHA256 一致（`93A39610…D7B44F5`）。

## 5. M-4 账号管理分页（只取证，不改）

- 前端：`AccountManagementView.vue:113` `orgPersonService.listLoginAccounts()`，
  门面是 `domainFacades.ts` 的 `listLoginAccounts: () => guardEnvelope(api.get('/person/list/-/next/100'))`
  —— 固定游标 `-`、固定 100 条，然后在 `:149` 客户端 `slice` 分页。
- 后端：**确实提供** keyset 分页参数：`organization_assemble_control/src/u2_router.rs:28`
  注册 `GET /organization/assemble/control/person/list/{flag}/next/{count}`（另有 prev）。
- 结论：不是「后端无分页、不可修」，而是**前端没用**。建议（不在本任务做）：
  用 `next/prev` 游标（或至少把 count 提高并保留服务端 total）替代「全量拉 100 再切片」。
  数据超过 100 条时当前页面会**静默丢人**（分页器只对前 100 条生效），这是比性能更重要的正确性问题。

## 6. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `pnpm exec vitest run apps/desktop/src/views/WorkbenchToday apps/desktop/src/views/MessageCenterView` | 0（3 files / 5 tests passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

未改后端、未碰 `.local.keys`、未 git add/commit/push。
