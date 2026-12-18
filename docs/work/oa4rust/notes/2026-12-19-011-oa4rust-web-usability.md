# oa4rust Web 逐页可用性排查（返回状态缺口 + 最小修复）

- 日期：2026-12-18
- 范围：`oa4rust/frontend/apps/desktop`（Vue 3 + vue-router 5 + TanStack Query）。
- 路由清单来源：`apps/desktop/src/main.ts:35-242`（34 条 path，含登录、工作台、审批、组织、内容中心、个人、日历、考勤、后台、OAuth 与兜底）。
- 判据：入口 → 端点 → 反馈（loading / empty / error / success），按钮是否真的发请求、表单是否防重复提交、分页/筛选是否生效、跳转与返回状态。

## 1. 本轮排查的页面（此前审计未逐页覆盖的 8 个）

| # | 路由 / 页面 | 入口 | 端点（服务层） | 反馈证据（file:line） | 结论 |
|---|---|---|---|---|---|
| 1 | `/workbench/today` WorkbenchToday | 今日概览卡 | `workbenchService.listMyTodos/unreadCount/countStarted/listRecentMessages`、`contentCenterService.listForReview` | 查询 `WorkbenchToday.vue:73-86`；错误横幅 + 重试 `:14-17`、`:87`；空值占位 `?? '—'` `:22` | 完整（错误由 vue-query 的 isError 汇总） |
| 2 | `/approval/todo` ApprovalTodo | 待办列表 | `approvalTaskService` 待办查询 | 列表分页/筛选在页面内；详情入口 `ApprovalTodo.vue:26,35` | 完整（本轮只作为详情入口核对） |
| 3 | `/approval/cc` ApprovalCcView | 抄送页签 | `listMyReads` / `listMyReadCompleted` | 两个独立 query `ApprovalCcView.vue:82,104`（`enabled` 守卫 `:106`）；loading/error/empty 各三支 `:15-17`、`:42-44`；分页 `:61` | 完整 |
| 4 | `/approval/detail/:id` ApprovalTaskDetail | 待办/抄送/工作台 | `approvalTaskService.getTaskDetail/listAttachments/listFlowLog/approveTask/rejectTask/saveFormData` | 详情 query `ApprovalTaskDetail.vue:130`、附件 `:212`、流转 `:217`；错误 `:15-17`、loading `:143`、表单只读提示 `:60`、不可办理原因 `:96`、提交中禁用 `:98-99` | **发现缺口：返回状态写死**（见 §2） |
| 5 | `/content/files` ContentFilesView | 内容中心文件空间 | 目录树 + 文件列表 query | `AsyncState` `ContentFilesView.vue:190`；错误 `:21`；上传反馈 `:48-49`、重试 `:272`；分页 `:258`；筛选/目录变更重置页码 `:37-39` | 完整 |
| 6 | `/content/collect` CollectView | 我的收藏 | `collectService.list/create/remove` | 列表 `CollectView.vue:20`；`AsyncState :169`；空态 `:175`；分页 `:191`；新建错误 `:159`、写回错误 `:166`；删除二次确认 `:196-205` | 完整 |
| 7 | `/admin/settings` Settings | 后台设置 | `GET /config/system`、`POST /config` | 读取 `Settings.vue:118` + 失败 toast `:133`；保存 `:149` + `saving` 防重复 `:84,146-152` | 完整 |
| 8 | JPush 相关视图 JPushApp | 推送管理 | 设备/模板列表、推送写操作 | 列表错误 `JPushApp.vue:154-188`；`AsyncState :71,101`；破坏性操作二次确认 `:303,309,314,333,421`；写失败信封判定 `:228-231,336-343` | 完整 |

选择这 8 个的理由：它们不在 2026-11-21/22 那批页面审计的点名清单里，且覆盖了「工作台 / 审批 / 内容 / 后台 / 推送」五类不同取数形态（vue-query、手写 ref、表单写操作）。

## 2. 缺口：审批详情的「返回」与提交后落点写死成待办

**机制**：`ApprovalTaskDetail.vue` 的返回链接是字面量 `to="/approval/todo"`（旧 `:11`），提交成功后也是 `router.push('/approval/todo')`（旧 `:280`）。但详情页可以从 `/approval/todo`、`/approval/cc`（`ApprovalCcView.vue:32`）、`/workbench/todo`（`WorkbenchTodo.vue:114`）进入。从抄送页进来的人办完/看完被丢进一个**不包含该条目**的待办列表，还得自己再点回抄送 —— 这就是 ⑤「页面跳转与返回状态」的实证缺口。

**修法（最小）**：从 vue-router 的 history 状态取来源页，返回链接与提交后跳转共用同一个 `backTarget`；没有上一页（深链直达）时保持旧行为回待办。

```ts
const backTarget = computed(() => {
  const back = router.options?.history?.state?.back
  return typeof back === 'string' && back.startsWith('/') ? back : '/approval/todo'
})
```

只改详情视图一处；不改路由表、不改服务层。

## 3. RED → GREEN 原文

新守卫：`apps/desktop/src/views/approvalDetailReturnState.contract.test.ts`（2 支；mock `vue-router` 的 `options.history.state.back`，真实挂载详情视图）。

修复前（RED）：

```
AssertionError: 返回链接写死了别的列表: expected '/approval/todo' to be '/approval/cc' // Object.is equality
Expected: "/approval/cc"
Received: "/approval/todo"
```

修复后（GREEN）：

```
✓ frontend/apps/desktop/src/views/approvalDetailReturnState.contract.test.ts (2 tests)
✓ frontend/apps/desktop/src/views/R5.approvalDetail.contract.test.ts (7 tests)
✓ frontend/apps/desktop/src/contracts/R526.taskStatusText.contract.test.ts (10 tests)
✓ frontend/apps/desktop/src/views/R500.taskDetailRawValues.contract.test.ts (5 tests)
✓ frontend/apps/desktop/src/contracts/R538.approvalFormFields.contract.test.ts (8 tests)
Test Files  5 passed (5)
     Tests  32 passed (32)
```

第二支是回归臂：深链直达（`back` 为 null）仍必须回 `/approval/todo`，旧实现本来就绿，修复后仍绿。

## 4. 验证命令与退出码

```
cd oa4rust/frontend/apps/desktop && npm run typecheck   → exit 0
cd oa4rust && npx vitest run <上面 5 个文件>             → exit 0（32 passed）
cd oa4rust && npx biome check --error-on-warnings oa4rust/frontend/apps/desktop/src/views/approvalDetailReturnState.contract.test.ts → exit 0
```

## 5. 已知边界 / 未做

- `ApprovalTaskDetail.vue` 在 HEAD 上本来就有 biome 告警（`noUnusedImports` 两处、`useTemplate` 一处、import 排序与格式）。它们不在本轮改动行上，修它们会整体重排 import、把 R5/R538 的行号断言全部顶红 ⇒ 本轮只记录、不修。
- 没有跑全量 vitest / e2e（任务要求只跑定向测试）。
- 其余 27 条路由未逐页读；本轮只覆盖上表 8 页。
- 未 git add/commit/push。
