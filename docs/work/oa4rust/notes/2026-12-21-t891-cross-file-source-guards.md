# 跨文件源码守卫失配修复（t891）

- 日期：2026-12-21
- 文件：
  - `oa4rust/frontend/apps/desktop/src/views/R80.contentReviewList.contract.test.ts`（删 ⑤）
  - `oa4rust/frontend/apps/desktop/src/views/R91.workbenchPendingContent.contract.test.ts`（删 ④ 里钉 R4 的那段）

## 1. 取证：原意与覆盖者

| 守卫 | 原意 | 现状 | 覆盖者 |
|---|---|---|---|
| R80 ⑤（:141-147） | 钉 R15 **测试文件**里仍写着新端点 needle（`{ verb: 'post', path: '/document/filter/list/1/size/50/manager' }`、`api.post(...)` 源码串）、旧端点已清零、无 skip、保留 `toEqual([` | 这是在钉另一个测试文件的源码写法，R15 行为化后原文变了 → 稳定红 | R15 的审核写行为断言由 `ContentReviewView` 的挂载用例（`ContentReviewView.reviewBusy.contract.test.ts`：确认前零请求、确认后恰好一次真实写请求、失败原文回显）覆盖；「禁 skip」属测试风格，不需要跨文件守卫 |
| R91 ④（R4 段） | 钉 R4 **测试文件**里仍含 `workbenchService.listMyTodos` / `unreadCount` / `listRecentMessages` | R4 测试行为化后 needle 变了 → 稳定红 | R4 自身的行为用例 + 工作台挂载用例（`WorkbenchToday.startedCount.contract.test.ts`、R91 的挂载用例） |

## 2. 改动

- 删除 R80 的 ⑤ 整条 it，原位留注释说明覆盖者。
- 删除 R91 ④ 里 `readFileSync(R4…)` + 三条 `toContain` 循环，原位留注释。
- 其它断言（R35 段落、门面键、系统管理键）保持不动。

## 3. 注入反证（如实说明）

本轮**没有新建守卫**（只是删除被行为断言覆盖的跨文件源码守卫），所以没有新的注入对象。
覆盖者本身是既有的行为用例，它们对行为破坏的红已由各自文件的既有反证维护。

## 4. 验证

| 命令 | 结果 |
|---|---|
| `vitest run` R80 + R91 | 0（2 files / 8 tests passed） |
| `pnpm exec vitest run`（全量） | 0（377 files / 2575 tests） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
