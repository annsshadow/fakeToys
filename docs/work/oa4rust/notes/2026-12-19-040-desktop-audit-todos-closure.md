# desktop 审计待办收口：markRead 防抖 / 审核确认 busy / AccountManagement 分页（t486）

- 日期：2026-12-19
- 来源：`docs/work/oa4rust/notes/2026-12-19-039-desktop-behavior-audit.md` §3 的三条待办
- 结论：**#1、#3 在当前树上已修复（非本单改动，已逐条取证）；#2 本单修复。**

## 1) MessageCenterView.markRead 防抖 → 已在当前树修复

- `MessageCenterView.vue:65-66`：`const markingRead = new Set<string>()`（注释「在途去重」）。
- `:77-78`：`if (markingRead.has(conversationId)) return; markingRead.add(conversationId)`。
- `:89-91`：`finally { markingRead.delete(conversationId) }`。
- 同 tick 连点同一会话只会发一次请求；不同会话仍可并行。属于 t485 之后由其它任务落地的修复，本单不重复改。

## 2) ContentReviewView 审核确认 busy → 本单修复

- 缺陷：`ConfirmDialog`（`ContentReviewView.vue:140`）没有 `busy`，`review()` 也没有重入守卫；确认框关闭后请求仍在飞，连点「确认执行」会重复提交。
- 修法（最小）：
  - `const reviewBusy = ref(false)`；
  - `review()` 首行 `if (reviewBusy.value) return`，随后置位，`finally` 复位；
  - `ConfirmDialog` 绑定 `:busy="reviewBusy"`。
- 可证伪测试：`ContentReviewView.reviewBusy.contract.test.ts`（3 条：守卫+复位、对话框绑定、失败原文回显）。
  - **RED（HEAD 视图，未实现）**：`Test Files 1 failed (1)` / `Tests 2 failed | 1 passed (3)`。
  - **GREEN**：`Test Files 1 passed (1)` / `Tests 3 passed (3)`。
  - **注入反证**（删掉 `if (reviewBusy.value) return`，SHA256 还原一致）：`Tests 1 failed | 2 passed (3)`。

## 3) AccountManagementView 客户端分页 → 判定为非缺陷（当前树已按游标分页）

- `AccountManagementView.vue:129-135`：首屏只取一页（后端 `count.clamp(1,100)`）。
- `:140-169`：`extraAccounts` + keyset 游标（上一页末行 `unique_id`）+ `mergeAccounts` 去重 + `hasMore`（有总数比总数，没有则满页才给按钮）。
- `:91-95`：模板有「加载更多」按钮，`loadingMore` 禁用 + `:92` 文案。
- `:170+`：`loadMore()` 有 `loadingMore`/`hasMore` 守卫、游标缺失显式报错。
- 判定：不是「全量拉取后前端切片」；t485 的 L 级观察已过时，无需改动。

## 4) 门禁

| 命令 | 结果 |
|---|---|
| `pnpm typecheck` | EXIT=0 |
| 定向 `vitest run apps/desktop/src/views/ContentReviewView` | EXIT=0（3 passed） |
| 全量 `pnpm exec vitest run` | EXIT=0：357 files / 2659 tests passed |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

未碰 `.local.keys`，未 git add/commit/push。
