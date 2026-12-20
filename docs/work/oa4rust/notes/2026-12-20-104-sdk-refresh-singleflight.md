# desktop SDK 401 刷新：single-flight 取证（t761）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 结论：**已验证无需修改**。现有实现本来就是 single-flight，并有重试上限与刷新端点自保护。
- 零代码改动。

## 1. 取证（file:line）

| 关注点 | 结论 | 证据 |
|---|---|---|
| 并发刷新是否共享同一个 Promise | **是**：`refreshPromise` 未决时后来者直接 await 同一个 Promise；结算后在 `finally` 里清空 | `oa4rust/frontend/packages/core/src/api.ts:109-122` |
| 401 → refresh → retry 路径 | 401 且允许刷新时 await `refreshSession()` 再带 `retried: true` 重放一次；refresh 抛错则走 `authenticationFailed` | `packages/core/src/request.ts:75-87` |
| 重试是否有上限 | **有，恰好一次**：`requireAuth !== false && !retried && !isRefreshRequest` | `packages/core/src/requestPolicy.ts:66-71` |
| 刷新端点自身 401 是否再刷新 | **否**：`isRefreshRequest(path)` 命中 `/authentication/refresh` | `packages/core/src/api.ts:105-107`、`requestPolicy.ts:71` |
| 刷新失败如何处理 | `authenticationFailed`：若 cause 已是 `AuthenticationError` 原样透传（同一次失败只通知一次），否则调用 `authenticationFailureHandler`（登出/清会话）并返回 `AuthenticationError` | `packages/core/src/api.ts:124-138` |
| 刷新风暴是否可能 | **不会**：N 个并发 401 共用同一个 `refreshPromise`，只打一次刷新端点 | `api.ts:109-122` |

## 2. 回归覆盖

`packages/core/src/api.session401.test.ts`（t665 加的 fetch 级用例）实跑通过，覆盖：
- 401 → refresh 恰好一次 → 重放成功、不登出；
- 401 且 refresh 也 401 → refresh 只发一次、登出回调恰好一次、原请求 reject；
- 登录类端点 401 不触发 refresh。

## 3. 为什么没有注入反证

任务第 4 条明确：已正确则不改代码、只写 note 结单，因此不做「去掉 single-flight」的注入（那会临时改坏正确实现，且已有用例覆盖刷新失败路径）。

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| 定向 vitest（api.session401） | 0（3 passed） |
| `pnpm typecheck` | SKIP（零代码改动，如实标注） |
| `node scripts/check-docs-integrity.mjs` | 0 |
