# ContentReviewView.reviewBusy：源码断言 → 真挂载行为断言（t732）

- 日期：2026-12-20
- 文件：`oa4rust/frontend/apps/desktop/src/views/ContentReviewView.reviewBusy.contract.test.ts`

## 1. 逐条判断

| 原断言（t486/t650） | 判断 | 新形式 |
|---|---|---|
| `const reviewBusy = ref(false)` | 可行为化（真挂载） | 用连点两次只发一次请求证明防重 |
| `if (reviewBusy.value) return` | 不可单独隔离（见 §3） | 由组合注入证明覆盖 |
| `reviewBusy.value = true` | 同上 | 同上 |
| `finally { reviewBusy.value = false }` | 同上 | 同上 |
| `<ConfirmDialog :busy="reviewBusy"` | 同上 | 同上 |
| `describeFailure('审核失败', error)` | 可行为化 | 失败 mock → 断言 `[role=alert]` 含服务端原文「文档已被锁定」 |

内置 mutate 元测试：原文件没有；反证由外部注入证明（§3）。

## 2. 新测试（真挂载，jsdom）

`vi.mock` 了 `@oa4rust/sdk`（api：列表 POST 回真实行数组，写端点 300ms 延迟并可失败）、`@oa4rust/sdk/vue`（useSession）、`@tanstack/vue-query`（useQuery 直接跑 queryFn）。
流程：挂载 → 点待审行打开抽屉 → 填审核意见 → 点「通过」→ 断言**确认前零请求** → 同一 tick 连点两次「确认执行」→ 断言**恰好一次**请求 → 断言错误条显示服务端原文。

GREEN：`Test Files 1 passed / Tests 1 passed`。

## 3. 注入证明（改坏行为→精确红→SHA256 还原）

- 只删 `if (reviewBusy.value) return`：**仍绿**（`pendingAction.value = null` 也挡住第二次）；
- 只删 `pendingAction.value = null`：**仍绿**（`reviewBusy` 守卫挡住）；
- **两处同时删**（把防重机制整段移除）：

```
× 确认前不发请求；在途时确认按钮禁用；失败回显服务端原文
Tests  1 failed (1)
AssertionError: expected 2 to be 1 // Object.is equality
```

`ContentReviewView.vue` 按 SHA256 还原一致。
结论：`reviewBusy` 与 `pendingAction` 是互为兜底的双保险，单独删任何一处都不可观测；测试钉住的是「整体防重」，这正是它的契约意图。

## 4. 格式无关证明

新测试完全基于挂载后的 DOM 与请求，不读源码文本，因此对空白/引号/import 顺序结构性免疫（无需再证明旧 needle 红：旧源码断言已整体删除）。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| 定向 vitest | 0（1 passed） |
| `pnpm typecheck` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |
