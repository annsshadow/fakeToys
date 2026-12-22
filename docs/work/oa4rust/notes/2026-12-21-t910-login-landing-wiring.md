# loginLanding：源码接线断言转挂载行为断言（T910）

- 日期：2026-12-21
- 范围：`oa4rust/frontend/packages/core/src/loginLanding.contract.test.ts`（只改这一份测试）
- 选行：**note 152 第 53 行** `packages/core/src/loginLanding.contract.test.ts`（M 档：73 行 / 9 断言 / 0 变异 / node 纯逻辑）。
- 理由：该族 ②③④ 已是纯行为断言，①⑦ 是 main.ts 源码（不可行为化），⑤⑥ 是两只 .vue 的接线断言且 harness 在 t904 已经建好；`packages/core` 不在当前在途改动里（在途只有 `packages/apis/src/index.ts`）。

## 1. 逐条判断（原 7 条）

| 原断言 | 分类 | 处置 |
|---|---|---|
| ① `DEFAULT_LANDING === '/workbench/today'` + `main.ts` 含工作台路由、不含 `/dashboard` | 混合 | 常量断言保留（纯值）；**main.ts 那一半保留源码判据**：main.ts 有副作用（建 app），不可 import，路由表行为需要整 app 启动 |
| ② 已注册且非登录页的目标原样保留 | 已是行为 | 保留 |
| ③ 未知/已裁撤目标与登录页自身回落到默认落地页 | 已是行为 | 保留 |
| ④ 真实 router 下 catch-all 未知路径无路由名、工作台有 | 已是行为 | 保留 |
| ⑤ LoginScreen 仍先做同源收敛，再接入落地页收敛；不得 `replace('/dashboard')` | 可行为化 | **改行为**：真挂载 LoginScreen，`redirect=/dashboard`（同源但已裁撤）⇒ 路由收到 `/workbench/today`；`/approval/todo` ⇒ 原样保留 |
| ⑥ OAuth 回调不再硬编码 `/dashboard`，用 `DEFAULT_LANDING` | 可行为化 | **改行为**：真挂载 OAuthCallback（`code`+`state`、fetch 成功、会话已认证）⇒ `router.replace` 恰好收到 `DEFAULT_LANDING`，且不含 `/dashboard` |
| ⑦ 已登录用户经未知路径重定向到登录页时由守卫送回工作台 | 不可行为化 | **保留源码判据**：同上，路由守卫只能在整 app 启动时行为化 |

## 2. Harness

`packages/core` 测试内真挂载两只 `.vue`（jsdom + `createApp`）：
`vue-router` 用 `importOriginal` 只覆盖 `useRoute`/`useRouter`（保留 `createRouter` 给 ④ 用），
`@oa4rust/sdk/vue` 的 `useSession` 替身提供 `login/init/isAuthenticated`，
`fetch` 用 `vi.stubGlobal` 替身。`@oa4rust/sdk` 本身不替身（`DEFAULT_LANDING`/`resolveLandingPath`/`resolveSafeRedirect` 都是真身）。

因 `packages/core` 的 tsconfig 不含 `.vue` 类型，两处动态 import 前加了带理由的 `@ts-expect-error`。

## 3. 注入证明（改坏行为 → 精确红 → 还原 SHA 一致）

把 `OAuthCallback.vue` 的 `router.replace(DEFAULT_LANDING)` 注入成 `router.replace('/dashboard')`：

```
× OAuth 回调（行为）：登录成功回 DEFAULT_LANDING，不回 /dashboard
AssertionError: expected [ '/dashboard' ] to deeply equal [ '/workbench/today' ]
```

还原后 `OAuthCallback.vue` SHA256 前后一致：

```
A6BA17273426A7AEB0A3043F27865025991DCABABF16517EC68D1D55D24B492A
```

## 4. 格式无关证明（只改空白）

把 `LoginScreen.vue` 的 `resolveLandingPath(target, …)` 改成 `resolveLandingPath (target, …)`（纯空白）：

- 挂载行为用例仍 **7 passed**；
- 旧 needle `toContain('resolveLandingPath(')` 命中 **False** ⇒ 旧断言必红。

随后还原，`LoginScreen.vue` SHA 回到 `CFDDA736FCF0E724EB65EBCAFC26D517150DD12EE3DBC92F3355467898EB94B6`。

## 5. 门禁（exit code）

| 命令（`oa4rust/`） | 退出码 | 结果 |
|---|---|---|
| `npx vitest run frontend/packages/core/src/loginLanding.contract.test.ts` | 0 | 7 passed |
| `npm run typecheck` | 0 | 全包通过 |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 6. 边界

- 只改这份测试；产品代码零改动（注入/格式实验后逐字节还原并复核 SHA）。
- 未编辑 note 152；未碰 `.local.keys`；未 git add/commit/push。
