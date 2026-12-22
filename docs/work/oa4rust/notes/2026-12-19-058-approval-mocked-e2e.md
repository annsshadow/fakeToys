# mocked e2e：审批通过/驳回（含业务失败）（t512）

- 日期：2026-12-19
- 接续 t509（note 057 §6）。**mocked 契约用例**：后端由 `page.route` 拦截，不证明真实后端集成；真实集成由 Rust 测试与 live e2e（CI）负责。未改既有 live e2e。
- 新增：`oa4rust/e2e-mocked/approval.write.spec.ts`

## 1. 端点与响应形状（先读代码）

| 端点 | 调用点 | mocked 响应 |
|---|---|---|
| `GET /processplatform/service/processing/task/{id}` | `domainFacades.ts:104-105`；视图 `ApprovalTaskDetail.vue:206-209`（`response.data.data ?? response.data` 作为 basic） | `{type:'success', data:{id:'task-1', work:'work-1', title:'测试审批任务', person:'e2e-user', task_status:'active'}}` |
| `GET ${SURFACE}/attachment/list/work/{workId}` | `domainFacades.ts:106-107`；视图 `:288` | `{type:'success', data:[]}` |
| `GET ${SURFACE}/worklog/list/workorworkcompleted/{workId}` | `domainFacades.ts:108-109`；视图 `:293` | `{type:'success', data:[]}` |
| `POST /task/{id}/complete` | `domainFacades.ts:112-113`；视图 `:350` | 成功 200；失败用例 400 `{type:'error', message:'意见必填'}` |
| `POST /task/{id}/reject` | `domainFacades.ts:114-115`；视图 `:351` | 成功 200 |

另：`page.goto` 会整页重载，所以 mock 里必须同时处理 `GET /authentication/who`（返回用户）重建会话，否则会被 requiresAuth 守卫重定向到登录页。

## 2. 用例与断言

- `approve-ok`：填 `#approval-opinion` → 点「审批通过」→ 断言 `POST /task/task-1/complete` 载荷 `toMatchObject({opinion:'同意，请继续'})`、只发一次。
- `reject-ok`：点「驳回」→ 断言 `POST /task/task-1/reject` 载荷含 opinion。
- `approve-fail`：400 → 错误元素可见（`.error-msg, [role="alert"]`）、「审批通过」按钮恢复可点。

实跑：

```
ok 1 ... 审批动作（approve-ok）：载荷含意见、界面反馈与按钮状态一致 (771ms)
ok 2 ... 审批动作（reject-ok）：载荷含意见、界面反馈与按钮状态一致 (628ms)
ok 3 ... 审批动作（approve-fail）：载荷含意见、界面反馈与按钮状态一致 (707ms)
3 passed (4.0s)
```

## 3. 注入反证

把 `ApprovalTaskDetail.vue` 的 `if (action === 'approve')` 改成 `'approve-injected'`（通过分支走不到）：

```
before 3078AFFC8CA80C9F7F01CA200CAD36AC211E343CE6B5BD9920C3CA3AC5354595
  Error: expect(received).toHaveLength(expected)  Expected length: 1
  2 failed | 1 passed        INJECTED=1
after  3078AFFC8CA80C9F7F01CA200CAD36AC211E343CE6B5BD9920C3CA3AC5354595
sha256_equal=True；还原后整套 9 passed   RESTORED=0
```

## 4. 门禁退出码

| 命令 | 退出码 |
|---|---|
| `pnpm exec playwright test --config=playwright.mocked.config.ts` | 0（9 passed） |
| `pnpm typecheck` | 0 |
| `pnpm exec vitest run`（全量） | 0（2659 passed） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 未确证 / 说明

- 本轮未发现真实产品缺陷；who mock 缺失是测试搭建问题，不是产品问题。
- 未在真实后端上跑（mocked 定位声明）。
