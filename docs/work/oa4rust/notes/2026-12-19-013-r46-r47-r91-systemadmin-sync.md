# R46/R47/R91 契约断言同步（t392）：3 条 systemAdmin 过时 + 1 条真实回归

- 日期：2026-12-18
- 来源：captain 复核 t391 时发现（t384 删除 `domainFacades.systemAdminService` 后的跨任务红灯）
- 范围：`oa4rust/frontend/apps/desktop/src/views/` 三个契约测试；未改产品代码。

## 1. 取证：逐条失败根因

命令：`cd oa4rust && pnpm exec vitest run apps/desktop/src/views/R46.approvalDoneFields.contract.test.ts apps/desktop/src/views/R47.workbenchTodoFields.contract.test.ts apps/desktop/src/views/R91.workbenchPendingContent.contract.test.ts`

改前：`Test Files 3 failed (3)` / `Tests 4 failed | 6 passed (10)`。

| 用例 | 原文 | 根因 | 定性 |
|---|---|---|---|
| R46 ① | `AssertionError: 顶层键被改 systemAdmin: systemAdminService: expected … to contain 'systemAdmin: systemAdminService'` | t384 删除 `systemAdminService`（`deadWrappersRemoved.contract.test.ts:21` 断言它 `undefined`） | **过时断言** |
| R47 ① | 同上 | 同上 | **过时断言** |
| R91 ④ | `AssertionError: 门面键被改 systemAdmin: systemAdminService: …` | 同上 | **过时断言** |
| R91 ③ | `AssertionError: 错误文案应含网络中断: expected '今日概览数据加载失败：__vite_ssr_import_3__.work…' to contain '网络中断'`，完整为 `今日概览数据加载失败：__vite_ssr_import_3__.workbenchService.unreadCount is not a function重新加载` | t384 同时删除了 `workbenchService.unreadCount`，但 `WorkbenchToday.vue:83` 与 `MessageCenterView.vue:42` 仍在调用 | **真实跨任务回归（不是过时断言）** |

`git diff packages/apis/src/domainFacades.ts` 可见：

```
-  unreadCount: (consume?: string) => {
-export const systemAdminService = {
-  systemAdmin: systemAdminService,
```

## 2. 改法（只动三个测试）

- `R46.approvalDoneFields.contract.test.ts:76`、`R47.workbenchTodoFields.contract.test.ts:76`、`R91.workbenchPendingContent.contract.test.ts` 的五键循环：
  - 保留 `workbench / approval / org / content` 四键的 `toContain` 断言（强度不变）；
  - `systemAdmin` 从循环里移出，改成显式的不存在断言：
    `expect(facade, 'systemAdminService 已被 t384 删除').not.toContain('systemAdmin: systemAdminService')`。

## 3. RED → GREEN

- RED（改前）：`Tests  4 failed | 6 passed (10)`，`Test Files  3 failed (3)`。
- GREEN（改后）：`Test Files  1 failed | 2 passed (3)`，`Tests  1 failed | 9 passed (10)`。
  - R46 3/3 绿、R47 3/3 绿；
  - R91：① ② ④ 绿，**③ 仍红**，原因见下。

## 4. 仍红的一条：R91 ③（阻塞，需 t384 侧处理）

`workbenchService.unreadCount is not a function`：t384 的清理把仍在使用的包装删掉了。
按本任务「不改产品代码、不碰 t384 已完成的 packages/apis 删除逻辑」的边界，我**没有**修它。
需要的修法（二选一，由 captain 定）：
1. 在 `packages/apis/src/domainFacades.ts` 恢复 `unreadCount`（最小、保持两个视图不动）；
2. 若产品确实要移除未读数，需同步改 `WorkbenchToday.vue:83`、`MessageCenterView.vue:42` 与相关契约测试（属产品改动）。

## 5. 门禁退出码

| 命令 | EXIT |
|---|---|
| `cd oa4rust && pnpm exec vitest run packages/apis/src` | **0**（15 files / 389 tests passed，含 deadWrappers 守卫） |
| `node scripts/check-docs-integrity.mjs` | **0** |
| 三文件定向 vitest | **1**（唯一失败：R91 ③，t384 回归导致） |

## 6. attempt 2：captain 授权后恢复 unreadCount（收口）

captain 复核确认 F-392-1 是真实回归，并授权扩展边界：

1. `packages/apis/src/domainFacades.ts` 的 `workbenchService` 恢复（原文照 t384 删除前）：
   ```ts
   // t124：收件箱未读由后端按会话人统计；consume 形参仅为兼容旧调用保留（R27 锁签名），传值时忽略。
   unreadCount: (consume?: string) => {
     void consume
     return guardEnvelope(api.get('/message/assemble/communicate/message/inbox/unread/count'))
   },
   ```
2. `packages/apis/src/deadWrappersRemoved.contract.test.ts` 的「仍被使用的包装保留（防误删）」清单新增
   `expect(typeof facades.workbenchService.unreadCount).toBe('function')`；`countCompleted` 的应删断言保留不动。
3. 三条 systemAdmin 断言同步保留（第 2 节）。

RED→GREEN（本次内注入）：
- 把 `unreadCount` 临时改名禁用 → `R91.workbenchPendingContent` ③ 红（`Tests 1 failed | 3 passed`）。
- 还原后：`R91.workbenchPendingContent.contract.test.ts` → `Tests 4 passed (4)`。

最终门禁：

| 命令 | EXIT |
|---|---|
| 五文件（R46/R47/R91/R27/R4） | **0**（5 files / 23 tests passed） |
| `cd oa4rust && pnpm exec vitest run packages/apis/src` | **0**（15 files / 389 tests passed） |
| `node scripts/check-docs-integrity.mjs` | **0** |
| `cd oa4rust && pnpm typecheck` | **0** |
