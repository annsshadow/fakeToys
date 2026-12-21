# 自动化规则管理界面：取证与计划（t997）

- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 结果：**本轮未实施**（零代码改动）。已取证并给出最小实现计划。

## 1. 取证

### 后端请求/响应形状（我此前实现的 t984/t986）
- 列表：`GET /processplatform/service/processing/automation/rule?enabled=true&limit=&offset=` → `ActionResult { data: { enabled: bool, rules: [{ id, name, enabled, event, action, action_config }] } }`
- 创建：`POST .../automation/rule`，body `{ name, event_type, action_type, action_config }` → 成功回 `data` 为规则行；校验失败 400，消息**以字段名开头**（`name:` / `event_type:` / `action_type:` / `action_config.url:` / `action_config.title:` / `action_config.body:`）；name 重复 400 `name: 已存在`。
- 更新：`PUT .../automation/rule/{id}`，body `{ enabled: bool }` → 回规则行；无行 404。
- 删除：`DELETE .../automation/rule/{id}` → 回 `{ id }`；无行 404。
- 鉴权：`u4_session` + `shared::middleware::is_admin`（非 admin 403）。
- OpenAPI：这些路由已进生成物（`crates/openapi/src/lib.rs`，t986 重生成过）。

### 桌面端既有管理页风格
- 页面骨架：`PageHeader` + `AsyncState`/`EmptyState` + `o2-table`（见 `ApprovalDoneView.vue`、`AccountManagementView.vue`）。
- 表单 + 错误提示：字段级 `#xxx` id + `.error-msg`（role=alert，见 `Personal.vue`、`StartedWorkView.vue` 的 `describeFailure` 模式）。
- 二次确认：`ConfirmDialog`（`ApprovalTaskDetail.vue`、`StartedWorkView.vue`）。
- 权限判断：`useSession()`（`@oa4rust/sdk/vue`）+ `session.state.user?.roles` 含 admin；路由 meta 由 `main.ts` 的 admin 守卫兜底。

## 2. 实施计划（下一轮）

1. `packages/apis/src/domainFacades.ts`：在 `approvalTaskService` 里加四个方法（listAutomationRules / createAutomationRule / updateAutomationRule / deleteAutomationRule），不直连 api。
2. 新视图 `apps/desktop/src/views/AutomationRulesView.vue`：
   - `data-testid="automation-admin-view"`、列表行 `automation-rule-row`（name/enabled/event/action）；
   - 新建/编辑表单（enabled 开关、event_type 下拉 = task_completed、action_type 下拉 = webhook|message，按类型渲染 url 或 title/body）；
   - 错误按字段显示：`automation-form-error` 直接展示后端 400 原文（它以字段名开头）；删除用 ConfirmDialog；
   - 非 admin：不渲染（或只读提示）。
3. `main.ts` 注册 `/admin/automation-rules`（在 admin 守卫之下），并在系统管理导航里加入口。
4. 测试（真挂载，mock 门面）：
   - 列表渲染；
   - 创建成功后 `invalidateQueries`/重新拉取（断言第二次 GET）；
   - 400 字段错误显示；
   - 删除需确认（点取消不发请求）。
5. 注入反证：把错误提示吞掉（catch 里不写 formError）→ 400 用例红，SHA 还原一致。
6. 门禁：desktop typecheck、定向 vitest、docs-integrity。

## 3. 为什么本轮没做

这是一个跨 `packages/apis` + `apps/desktop` 的多文件改动（门面 4 方法 + 视图 + 路由 + 导航 + 测试 + 注入），本轮上下文不够，没写半截代码。

## 4. 门禁

| 命令 | 退出码 |
|---|---|
| desktop typecheck / 定向 vitest | SKIP（零代码改动，如实标注） |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 门面节（t1000，已实施）

在 `packages/apis/src/domainFacades.ts` 的 `approvalTaskService` 新增 4 个方法（全部走既有 `guardEnvelope(api.*)` 封装，不直连 axios）：

```ts
listAutomationRules: (params: AutomationRuleListParams = {}) =>
  guardEnvelope(api.get('/processplatform/service/processing/automation/rule', { params })),
createAutomationRule: (body: AutomationRuleCreate) =>
  guardEnvelope(api.post('/processplatform/service/processing/automation/rule', body)),
updateAutomationRule: (id: number, body: { enabled: boolean }) =>
  guardEnvelope(api.put(`.../automation/rule/${encodeURIComponent(String(id))}`, body)),
deleteAutomationRule: (id: number) =>
  guardEnvelope(api.delete(`.../automation/rule/${encodeURIComponent(String(id))}`)),
```

类型（同文件尾部导出）：`AutomationRule`（id/name/enabled/event/action/action_config）、`AutomationRuleList`（{ enabled, rules }）、`AutomationRuleListParams`（enabled/limit/offset）、`AutomationRuleCreate`（name/event_type/action_type/action_config）。

**测试** `packages/apis/src/domainFacades.automation.test.ts`（6 passed）：四个方法各自断言 URL/方法/body/query 参数；不传参数时 `params: {}`；列表响应解包（data.enabled / data.rules[0].name）；错误透传（`{type:'error', message:'name: 已存在'}` → rejects.toThrow 原文）。

**注入反证**：把 delete 的 id 拼接改坏（`${encodeURIComponent(String(id))}` → `${String(id)}x`）→
`AssertionError: expected [ { verb: 'delete', …(1) } ] to deeply equal [ { verb: 'delete', …(1) } ]`（1 failed | 5 passed）；SHA256 还原一致后复跑 6 passed。

**门禁**：`pnpm typecheck` = 0；定向 vitest = 0（6 passed）；docs-integrity = 0。


> 更正（同轮）：`api` 的 `params` 只接受 `Record<string, string>`，所以 `listAutomationRules` 把 query 值统一转字符串（`enabled=true&limit=10&offset=20`），测试相应断言 `{ enabled: 'true', limit: '10', offset: '20' }`。typecheck 因此为 0。
