# 登录 200+错误信封适配（t660）

- 日期：2026-12-20
- 范围：`oa4rust/frontend/packages/apis/src/index.ts`、`oa4rust/frontend/packages/sdk/src/session.ts`、两个测试文件

## 1. 取证

| 位置 | 现状 |
|---|---|
| `packages/apis/src/index.ts:50-51` | `authApi.login` 调 `api.post<never>('/authentication/login', data, { requireAuth: false, discardResponse: true })` —— 丢弃响应体，读不到错误信封 |
| `packages/sdk/src/session.ts:90-104` | `login` 发完请求直接 `init(true)`（who），再看 `state.user`；空则抛 `Login did not create a session` |
| 结果 | 口令错误时：多一次 `/authentication/who`，用户看到 "Login did not create a session" 而不是「账号或密码错误」；captcha invalid 同理 |

## 2. 修复（最小）

- `authApi.login`：去掉 `discardResponse: true`，保留响应体。
- `session.login`：读 `resp.error ?? resp.data.error`；
  - 有错误 → **直接抛** `AuthenticationError(loginErrorMessage(serverError))`，**不再调 who**；
  - 无错误 → 走原来的 `init(true)` + 空用户兜底。
- 新增 `loginErrorMessage`：`invalid credentials → 账号或密码错误`；含 `captcha → 验证码错误或已过期`；其它原样透出（不吞）。
- 401 语义未动（会话过期仍走 refresh/登出）。

## 3. 测试

- `packages/sdk/src/session.test.ts` 新增 2 条：
  - 错误信封 → `rejects.toThrow('账号或密码错误')` 且 `getSpy`（current-user）**未被调用**；
  - captcha 错误 → `验证码错误或已过期`。
- `packages/apis/src/apis-integration.test.ts` 的 `auth.login should call api.post with correct parameters` 同步：期望 `{ requireAuth: false }`（不再含 `discardResponse`）。

GREEN：`pnpm exec vitest run frontend/packages/sdk frontend/packages/apis` → 31 files / 467 tests passed。

**注入反证**（把 `session.login` 还原成旧实现：`discardResponse: true` + 不检查信封）：
```
× login surfaces the 200 error envelope and does not ask current-user
× login maps captcha errors to a readable message
AssertionError: expected [Function] to throw error including '账号或密码错误' but got 'Login did not create a session'
AssertionError: expected [Function] to throw error including '验证码错误或已过期' but got 'Login did not create a session'
Tests  2 failed | 11 passed (13)
```
文件按 SHA256 还原一致。

## 4. 未完成项（如实）

- **desktop 与 mobile 的页面级用例没有分别补**：本轮只在 SDK 层（两个 app 共用的 `session.login`）加了用例，并修了 apis 的既有断言。mobile 登录页是否同样走该 SDK 路径**未单独验证**。
- 因此验收里「desktop 与 mobile 各补/改用例」只完成了共享层部分。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm typecheck` | 0 |
| `pnpm typecheck:test` | 根 package.json 无此脚本（未跑） |
| `pnpm exec vitest run`（全量） | 0（358 files / 2671 tests） |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git add/commit/push。
