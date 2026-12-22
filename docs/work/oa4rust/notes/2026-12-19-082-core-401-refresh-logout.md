# core：401 → refresh → 失败 → 登出 的 fetch 级回归（t665）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 范围：`oa4rust/frontend/packages/core/src/api.session401.test.ts`（新增 3 条用例）+ 本 note。
- 补的是 t664 note 081 §4 未覆盖的 2b。

## 1. 既有 401 编排（取证）

| 事实 | file:line |
|---|---|
| 401 且 `shouldRefreshSession(requireAuth, retried, isRefreshRequest)` → `refreshSession()` → 带 `retried:true` 重放一次 | `core/src/request.ts:75-87` |
| 刷新端点判定：`path === '/authentication/refresh'` | `core/src/api.ts:105-107` |
| `refreshSession()` 是单飞 Promise：`POST /authentication/refresh`，`requireAuth:false`，`discardResponse` | `core/src/api.ts:109-122` |
| 认证失败唯一出口：cause 已是 AuthenticationError 时**原样透传**（同一次失败只通知一次）；否则调 `authenticationFailureHandler`（登出/清会话） | `core/src/api.ts:124-138` |
| 登录类端点：401 是凭据错误，不触发 refresh | `core/src/api.ts:140-148` |

## 2. 新增用例（fetch 级，行为断言）

`api.session401.test.ts`（`new ApiClient('/oa4rust-api')` + `setAuthenticationFailureHandler` + `vi.stubGlobal('fetch', ...)`；node 环境显式 stub `window.location.origin`）：

- **a)** 普通请求第一次 401 → refresh **恰好一次** → 重放成功：返回数据，登出回调**未**调用。
- **b)** 普通请求 401 且 refresh 也 401：refresh **只发一次**（刷新端点自身 401 不再刷新）、登出回调**恰好一次**（同一次失败不通知两次）、原请求 reject 为 `AuthenticationError`。
- **c)** `/authentication/login` 401（`requireAuth:false`）：不触发 refresh，直接上抛 `AuthenticationError`。

实跑：`Tests 3 passed`。

## 3. 注入反证

把 `api.ts:134` 的 `this.authenticationFailureHandler?.()` 注释掉（失败后不清会话）：

```
before D0FA2FB9E3170DEF36BF708E40A05EEA158EC21EA36A0998F98C979BEA31B860
 × b) 401 → refresh 也 401 → 只刷新一次、登出回调恰好一次、原请求 reject
 AssertionError: expected "vi.fn()" to be called 1 times, but got 0 times
 Tests  1 failed | 2 passed (3)      INJECTED=1
after  D0FA2FB9E3170DEF36BF708E40A05EEA158EC21EA36A0998F98C979BEA31B860
sha256_equal=True；还原后 3 passed   RESTORED=0
```

## 4. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `pnpm exec vitest run`（全量） | 0 | 2676 passed |
| `pnpm typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |
