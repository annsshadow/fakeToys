# desktop mocked Playwright e2e：登录写操作四类响应闭环（t507）

- 日期：2026-12-19
- 方案：t506 note 055 的方案 B（纯前端 mocked，不加载 globalSetup，不需要真实后端）。
- **这是 mocked 契约用例**：后端由 `page.route` 拦截，不证明真实后端集成；真实集成仍由 Rust 测试与 live e2e（CI，`playwright.config.ts`）负责。

## 1. 新增

| 文件 | 内容 |
|---|---|
| `oa4rust/playwright.mocked.config.ts` | 独立配置：`testDir ./e2e-mocked`、无 globalSetup、`baseURL http://127.0.0.1:5173/oa4rust/`、`webServer` 自动起 desktop 的 vite dev（端口 5173）、project `mocked-chromium` |
| `oa4rust/e2e-mocked/login.write.spec.ts` | 登录写操作的 mocked 闭环：`page.route('**/oa4rust-api/**')`，覆盖业务失败 400（带服务端文案）、409 冲突、网络超时（`route.abort('timedout')`），并对启动期其它请求做宽松成功 |

每条用例断言：
1. **请求载荷**：`POST /authentication/login` 的 body `{credential, password}`（`session.ts:96-99`）；
2. **界面反馈**：错误可见（`.error-msg, [role="alert"]`）且仍在 `/login`；
3. **状态一致**：loading 解除（按钮恢复可点），再点一次会发第二个请求（不是永久 disabled / 不重复提交）。

## 2. 实跑原文

```
Running 3 tests using 1 worker
  ok 1 [mocked-chromium] › e2e-mocked\login.write.spec.ts:62:3 › 登录失败（business-error）：载荷正确、错误可见、loading 解除、只发一次请求 (775ms)
  ok 2 [mocked-chromium] › e2e-mocked\login.write.spec.ts:62:3 › 登录失败（conflict）：载荷正确、错误可见、loading 解除、只发一次请求 (499ms)
  ok 3 [mocked-chromium] › e2e-mocked\login.write.spec.ts:62:3 › 登录失败（timeout）：载荷正确、错误可见、loading 解除、只发一次请求 (486ms)
  3 passed (4.8s)
```

## 3. 注入反证（字节级还原）

把 `frontend/packages/sdk/src/session.ts` 的 `'/authentication/login'` 改成 `'/authentication/login-injected'`（mock 不再命中，走宽松成功 ⇒ 无错误提示、无载荷）：

```
before E53E71604E794F356514A7A5F5BDF2AFABD24AF3F5B0CA28F66659B6C4588E75
  x  1 ... business-error (605ms)   x  2 ... conflict (577ms)   x  3 ... timeout (620ms)
  Error: expect(received).toHaveLength(expected)
  3 failed                              INJECTED_E2E=1
after  E53E71604E794F356514A7A5F5BDF2AFABD24AF3F5B0CA28F66659B6C4588E75
sha256_equal=True；还原后 3 passed (4.4s)   RESTORED_E2E=0
```

## 4. 门禁退出码

| 命令 | 退出码 |
|---|---|
| `pnpm exec playwright test --config=playwright.mocked.config.ts` | 0（3 passed） |
| `pnpm typecheck` | 0 |
| `pnpm exec vitest run`（全量） | 0（2659 passed） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 未覆盖（如实记录）

- 任务要求 3–5 条高风险流程；本轮只落了**登录**一条（四类响应里做了 3 类失败 + 载荷/状态断言）。**成功分支**（who 返回用户后跳工作台）与**审批通过/驳回、申诉审核、改密**三条流程未做：成功分支要整套 AppShell 启动依赖的 mock，其余页面需要逐个读选择器与请求形状，超出本轮可验证范围。
- 未发现真实产品缺陷（本轮只写了 e2e 配置与用例）。
- 这些用例不替代 live e2e 与 Rust 集成测试。
