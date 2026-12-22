# mocked e2e 继续：审批退回 / 指派转办 写操作闭环（t521）

- 日期：2026-12-19
- 接续 t514（mocked e2e，note 058）。**mocked 契约用例**：后端由 `page.route` 拦截，不证明真实后端集成（真实集成由 Rust 带库用例与 live e2e 负责）。
- 新增：`oa4rust/e2e-mocked/approval.rollback.spec.ts`（3 条）
- 运行：`cd oa4rust && pnpm exec playwright test --config=playwright.mocked.config.ts e2e-mocked/approval.rollback.spec.ts`

## 1. 端点与响应形状（先读代码）

| 端点 | 调用点 | mocked 响应 |
|---|---|---|
| `GET /processplatform/service/processing/task/{id}` | `domainFacades.ts` getTaskDetail；视图 `ApprovalTaskDetail.vue` 的 basic | `{type:'success', data:{id:'task-1', work:'work-1', title:'测试审批任务', person:'e2e-user', creator:'e2e-user', task_status:'active'}}` |
| `PUT /processplatform/service/processing/work/v2/{workId}/rollback` body `{reason}` | `domainFacades.approvalTaskService.rollbackTask`；视图 `submitRollback` | 成功 `{type:'success', data:{returned:true}}`；失败 403 `{type:'error', message:'work 已结束，不能退回'}` |
| `POST /organization/assemble/control/person/list/filter/1/size/20` | `orgPersonService.searchPeople`（OrganizationSelector 的 searcher） | `{type:'success', data:{data:[{id:'person-2', name:'张三', unitId:'u1'}], count:1}}` |
| `POST /task/{id}/transfer/{person}` | `domainFacades.approvalTaskService.transferTask`；视图 `submitTransfer` | `{type:'success', data:{id:'task-1', toPerson:'person-2'}}` |
| `GET /authentication/who` | 整页 `page.goto` 后会话重建 | `{type:'success', data:{unique:'e2e-user', roles:['admin']}}`（t514 记录：admin 页需 admin 角色） |

## 2. 三条流程与断言

1. **审批退回（rollback-ok）**：打开详情 → 点「退回」→ 填必填原因 → 「提交退回」→ **确认前断言零请求** → `ConfirmDialog`「确认退回」→ 断言恰好一次 `PUT …/work/v2/work-1/rollback`，body `{reason:'材料不全，请补充'}`。
2. **审批退回（rollback-fail）**：同上，服务端 403；断言错误条可见（`退回失败`）、按钮恢复可再次提交。
3. **指派/转办（assign-ok）**：点「指派/转办」→ 面板内搜索「张三」（人员目录端点）→ 选中结果 → 「提交指派」→ 确认前零请求 → 「确认指派」→ 断言恰好一次 `POST …/task/task-1/transfer/person-2`。

## 3. 结果与注入反证

GREEN：`3 passed (4.8s)`。

注入反证（把 `rollbackTask(workId.value, reason)` 改成 `rollbackTask(workId.value, '')`，随后按 SHA256 还原一致）：

```
Error: expect(received).toEqual(expected) // deep equality
> 147 |     expect(seen.rollback[0].body).toEqual({ reason: '材料不全，请补充' })
1 failed
```

## 4. 发现（未修，如实记录）

- **M**：403 的服务端信封原文在 SDK 层被替换为通用文案「没有权限执行该操作」（失败用例实测显示 `退回失败：没有权限执行该操作`，而不是 mock 里的 `work 已结束，不能退回`）。前端无法回显原文；若要让终态有可读原因，需要后端对终态返回带 message 的错误（或 SDK 保留 403 的 message）。SDK 属 packages/sdk，不在本单改动范围。
- **L**：AttendanceApp（申诉审核/考勤申诉）在 mocked 环境下未能可靠渲染（catch-all mock 下 `申诉审核` 按钮不可见，10s 超时），所以本单先用审批详情页的两个写流程；把考勤页做成 mocked e2e 需要逐查询准备响应形状，留待后续单。
- **L**：会议创建/编辑页（CalendarApp）未纳入本单（同样需要逐查询 mock）。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `cd oa4rust && pnpm typecheck` | EXIT=0 |
| mocked e2e 定向 | EXIT=0（3 passed） |
| `cd oa4rust && pnpm exec vitest run`（全量） | EXIT=0（357 files / 2659 tests） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

未碰 `.local.keys`，未 git add/commit/push。
