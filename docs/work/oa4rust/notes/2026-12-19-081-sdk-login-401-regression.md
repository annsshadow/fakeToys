# SDK 登录 401 语义与成功路径回归保护（t664）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 范围：`oa4rust/frontend/packages/sdk/src/session.test.ts`（新增 2 条回归用例）+ 本 note。
- 背景：t660（41adbab02）改了 `login`：先读 200 错误信封，有错直接抛 `AuthenticationError`，不再调 who。

## 1. 取证

| 事实 | file:line |
|---|---|
| login：POST 后读错误信封（顶层 `error` 或 `data.error`），有错即抛；否则 `init(true)`（who） | `packages/sdk/src/session.ts:98-117`（信封判断 `:112-113`，`init(true)` `:114`） |
| 401 的两类语义：登录接口 401 = 凭据错误；其它请求 401 = 会话失效 | `packages/core/src/errors.ts:21-26` |
| 401 刷新/重试编排在 request 层 | `packages/core/src/request.ts:7-45`（`refreshSession` 适配器 `:26`，刷新端点自身 401 不再刷新 `:29`） |
| `refreshSession()` 走 `request()`；登录类端点 401 不触发 refresh | `packages/core/src/api.ts:109`、`:127-140`、`:162-168` |

## 2. 新增回归用例（行为断言，不读源码文本）

- **a) HTTP 401 路径**：`post` 抛 `AuthenticationError` →
  `store.login()` 必须 reject（不当成功）、**who 一次都不调**、`isAuthenticated === false`。
- **c) 成功路径**：`post` 200 且无 error → `login` 返回 who 给的用户，且 who **恰好调一次**。

（t660 已加的「200 信封 error → 抛 AuthenticationError」用例保留在同文件，覆盖信封分支。）

实跑：`Tests 15 passed`（13 旧 + 2 新）。

## 3. 注入反证

把信封分支改成「有 error 也继续」：

```ts
if (serverError && false) throw new AuthenticationError(...)
```

```
before 1129322D971C2D62A4C4ADD085B35D5C5E8D3E5CEC73A698AA34ED5C963B1626
 × login maps captcha errors to a readable message
AssertionError: expected [Function] to throw error including '账号或密码错误' but got 'Login did not create a session'
AssertionError: expected [Function] to throw error including '验证码错误或已过期' but got 'Login did not create a session'
 Tests  2 failed | 13 passed (15)      INJECTED=1
after  1129322D971C2D62A4C4ADD085B35D5C5E8D3E5CEC73A698AA34ED5C963B1626
sha256_equal=True；还原后 15 passed      RESTORED=0
```

## 4. 未覆盖（如实）

- **b) 已登录会话里请求 401 且 refresh 失败 → 会话清空/登出**：该语义在 `packages/core` 的 request/api 层，需要 fetch 级 harness（core 的 api 测试设施），本轮预算不足，未写。建议下一轮在 `packages/core/src/api.test.ts` 的 fetch mock 上补。

## 5. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `pnpm typecheck` | 0 | 全包通过 |
| `pnpm exec vitest run`（全量） | 0 | 2673 passed |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

> `typecheck:test` 是 laiyipao miniapp 的脚本，本任务（oa4rust frontend）不适用。
