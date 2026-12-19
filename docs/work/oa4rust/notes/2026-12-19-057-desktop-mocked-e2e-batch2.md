# mocked e2e 补齐：登录成功分支（t509）

- 日期：2026-12-19
- 接续 t507（note 056）。**仍是 mocked 契约用例**：后端由 `page.route` 拦截，不证明真实后端集成；真实集成由 Rust 测试与 live e2e（CI）负责。
- 本轮在 `oa4rust/e2e-mocked/login.write.spec.ts` 上增补。

## 1. 新增：登录成功分支

用例：`登录成功：who 返回用户 → 跳转工作台并渲染 AppShell`

最小 mock 集（逐一列出）：

| 端点 | 响应 | 作用 |
|---|---|---|
| `POST /authentication/login` | 200 `{type:'success', data:null}` | 登录写请求（`session.ts:96-99`） |
| `GET /authentication/who` | 200 `{type:'success', data:{id:1, unique:'e2e-user', name:'E2E 用户', roles:['admin']}}` | 建立会话（`session.ts:55`） |
| 其余 `/oa4rust-api/**`（AppShell/工作台启动依赖） | 200 宽松成功 `{type:'success', data:{}}` | 不阻塞渲染；本用例只证「能进工作台」 |

断言：`toHaveURL(/workbench/)` + `getByTestId('workbench-today-view')` 可见。

## 2. 实跑原文

```
ok 1 ... 登录失败（business-error）...
ok 2 ... 登录失败（conflict）...
ok 3 ... 登录失败（timeout）...
ok 4 ... 登录成功：who 返回用户 → 跳转工作台并渲染 AppShell (417ms)
4 passed (3.6s)
```

## 3. 注入反证（本轮新增的这条用例）

把 `frontend/packages/sdk/src/session.ts` 的 `'/authentication/who'` 改成 `'/authentication/who-injected'`（mock 不再命中 → 无用户 → 停在登录页）：

```
before E53E71604E794F356514A7A5F5BDF2AFABD24AF3F5B0CA28F66659B6C4588E75
  - Expect "toHaveURL" with timeout 10000ms
    - unexpected value "http://127.0.0.1:5173/oa4rust/login"
  1 failed                INJECTED=1
after  E53E71604E794F356514A7A5F5BDF2AFABD24AF3F5B0CA28F66659B6C4588E75
sha256_equal=True；还原后 4 passed   RESTORED=0
```

## 4. 未完成（如实记录）

- **改密流程**：写了 mocked 用例（`#oldPwd/#newPwd/#confirmPwd` → `PUT /person/password`，成功清空 / 失败保留并显示服务端文案），但实跑时在「进入个人中心后点击『安全设置』」这一步超时（mocked 环境下表单未出现）。无法在剩余预算内定位，**已把这组用例从 spec 移除**，保持套件全绿；留待下一轮用真实选择器调试。选择器本身来自 `Personal.vue:58-73`（id 稳定）。
- **审批通过/驳回**：未做。`ApprovalTaskDetail.vue` 的选择器已读（`#approval-opinion`、驳回/审批通过按钮、`data-testid="approval-task-detail-view"`），但要 mock 待办列表、详情、流转日志、附件与写接口的响应形状，工作量大于剩余预算。
- 未发现真实产品缺陷。
- 不替代 live e2e 与 Rust 集成测试。

## 5. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `pnpm exec playwright test --config=playwright.mocked.config.ts` | 0 | 4 passed |
| `pnpm typecheck` | 0 | 全包通过 |
| `pnpm exec vitest run`（全量） | 0 | 2659 passed |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |


## 6. attempt 3 补记：改密流程（先红后绿）+ 真实缺陷修复

- 上一轮超时的原因：`Personal.vue` 并没有「安全设置」导航项，密码表单就在
  `data-testid="personal-password"` 区块里（`Personal.vue:54-75`，`#oldPwd/#newPwd/#confirmPwd`）。
  用例改为登录后直接 `goto('personal')` 并等 `#oldPwd` 可见。
- 新增两条 mocked 用例：改密成功（载荷 `{oldPassword,newPassword}`、成功后字段清空、按钮恢复可点）
  与业务失败（400 + 服务端文案、字段保留、错误可见）。
- **真实缺陷**：`Personal.vue` 的 `onError: () => { pwdError.value = '修改失败' }` 把错误对象整个吞掉，
  400 的具体原因（服务端文案）永远看不到。最小修复：
  `onError: (err) => { pwdError.value = err?.message ?? '修改失败'; toast.error(pwdError.value) }`。
- RED→GREEN：修前 `改密（business-error）` 红，原文 `Expected substring: "旧密码错误"` / `unexpected value "修改失败"`；
  修后 2 passed。
- 注入反证（把 onError 改回恒写「修改失败」）：`before 2640782E2398D7765F7547F16FEB5C862EB81D3F31AA02AF7311B8ED8AE3E886`
  → `1 failed | 1 passed`（`Expected substring: "旧密码错误"`）→ 还原后 SHA256 一致，整套 `6 passed`。
- 门禁：mocked e2e = 0（6 passed）、`pnpm typecheck` = 0、全量 vitest = 0（2659 passed）、docs-integrity = 0。
- 仍未做：审批通过/驳回。
