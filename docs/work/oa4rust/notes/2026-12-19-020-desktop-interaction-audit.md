# oa4rust desktop 逐页交互闭环审计（t402）

- 日期：2026-12-18
- 范围：`oa4rust/frontend/apps/desktop/src`（未动后端、未动 packages/apis、未 git 写操作）
- 去重：t370 已覆盖 WorkbenchTodo / MessageCenterView / DraftBoxView / ApprovalDoneView / ContentReviewView / MyTeamView；t391 修了 ApprovalDone 分页。本任务不重复报这些页面已有的结论。

## 1. 页面矩阵（main.ts 32 条命名路由）

| 路由 | 视图 | 本轮 |
|---|---|---|
| /login | LoginScreen | 矩阵 |
| / | AppShell | 矩阵 |
| /workbench/today | WorkbenchToday | **深查 + 修复** |
| /workbench/todo | WorkbenchTodo | t370 已查 |
| /workbench/messages | MessageCenterView | t370 已查 |
| /approval/todo | ApprovalTodo | 矩阵 |
| /approval/done | ApprovalDoneView | t370/t391 已查 |
| /approval/started | StartedWorkView | **深查** |
| /approval/start | StartProcessView | **深查（路由层）** |
| /approval/draft | DraftBoxView | t370 已查 |
| /approval/cc | ApprovalCcView | **深查（路由层）** |
| /approval/detail/:id | ApprovalTaskDetail | **深查（路由层）** |
| /org/directory | OrgDirectoryView | **深查（字段链）** |
| /org/team | MyTeamView | t370 已查 |
| /org/person/:id | PersonDetailView | **深查（字段链）** |
| /org/accounts | AccountManagementView | **深查（路由层）** |
| /content/documents | ContentDocumentsView | **深查（路由层）** |
| /content/channels | ContentChannelsView | 矩阵 |
| /content/review | ContentReviewView | t370 已查 |
| /content/files | ContentFilesView | **深查（上传）** |
| /content/search | SearchApp | 矩阵 |
| /content/collect | CollectView | 矩阵 |
| /content/recycle | RecycleApp | **深查（写操作）** |
| /content/detail/:id | ContentDetailView | **深查（路由层）** |
| /personal | Personal | **深查（写操作）** |
| /calendar | CalendarApp | **深查（写操作）** |
| /attendance | AttendanceApp | 矩阵（规模过大，只做 handler 静态扫描） |
| /admin/settings | Settings | 矩阵 |
| /admin/notifications | JPushApp | 矩阵 |
| /admin/announcements | AnnouncementAdmin | 矩阵 |
| /admin/log-viewer | LogViewerApp | 矩阵 |
| /oauth/callback/:platform | OAuthCallback | 矩阵 |

## 2. 审计方法（可复现）

1. **路由闭环**：用脚本解析 `main.ts` 路由 → 视图；解析 `domainFacades.ts` / `index.ts` 的 `对象 → 方法 → api.<verb>(路径)`；解析后端全部 `.route(...)`（括号配对）得到 (METHOD, 归一化路径)；对每个视图真实调用的门面方法判定「至少一条路径在后端存在」。前端 98 个可解析调用，后端 3283 条路由。
2. **交互 handler 扫描**：对每个 `.vue` 的 `<template>` 取 `@click/@submit` handler，括号配对取函数体，判定 async 且缺 `catch` / 缺用户可见反馈 / 缺 busy 防重。
3. 人工逐条读源码判定，不靠正则下结论。

## 3. 缺陷判定

### 3.1 实证缺陷（已修 1 处）

**「我发起的」卡片恒为 0（静默假数字）**
- `views/WorkbenchToday.vue:84` 调 `workbenchService.countStarted()` → `GET /processplatform/assemble/surface/work/count/currentperson`。
- 后端 `processplatform_assemble_surface/src/work.rs:32-46`：`work_count_credential_core` 把 `{credential}` 直接当 `xcreatorPerson` 进 SQL（`WHERE "xcreatorPerson" = $1`），**不解释 `currentperson` 这个特殊值** ⇒ 恒为 0（除非真有人叫 currentperson），不报错、卡片显示假数字。
- 修法（desktop 内最小改动）：改用同一权威数据源的分页端点 `approvalTaskService.listStarted()`（`POST ${SURFACE}/work/list/my/paging/1/size/20`，后端已注册），从 legacy 信封取 `count`（`data.count → count → data.total` 三层回退，取不到数字则占位「—」）。

### 3.2 已排除的「疑似缺陷」（逐个证伪）

| 候选 | 结论 |
|---|---|
| `orgPersonService.listLoginAccounts()` → `GET /person/list/-/next/100` | 非缺陷：后端 `control/src/routes.rs:37` 注册 `/person/list/{flag}/next/{count}`，`-` 是空 flag 的占位值 |
| `contentCenterService.getReviewAudit(id)` → `/document/{id}/review/audit${suffix}` | 非缺陷：视图调用不带 suffix（`ContentDetailView.vue:61`），后端 `cms_assemble_control/routes.rs:562` 注册该路径 |
| `contentCenterService.listMyDocuments({...})` → `/document/list/mine${suffix}` | 非缺陷：suffix 是 query string；后端 `routes.rs:571` 注册 `/document/list/mine` |
| `workbenchService.countStarted()` 之外的 `/work/count/...` 调用 | 无其它调用；`countStarted` 门面本身仍留在 packages/apis（超出本任务边界，未删） |

### 3.3 handler 扫描结果（未修，如实记录）

28 个 async handler 缺 catch/反馈/busy 之一（脚本口径）。抽查结论：
- `RecycleApp.vue` 的写操作（resume/permanentDelete/batch*）用了 `toast.error(...)` 与 `busy` 守卫，脚本未识别 `toast` 而误报。
- `CalendarApp.vue`、`Personal.vue`、`AttendanceApp.vue` 的部分 handler 缺 busy 或反馈，但多数 catch 里已有错误提示（分支复杂），本轮**没有**足够的 file:line 级证据推翻或确认，不凑数修复。

## 4. RED → GREEN 原文

新测试：`views/WorkbenchToday.startedCount.contract.test.ts`（jsdom 挂载 + mock sdk/vue-query）。

RED（把 `started` 的 queryFn 临时回退成 `countStarted()`，随后还原、SHA256 一致）：

```
  × 读我发起的 work 分页信封 count，不读 /work/count/currentperson
AssertionError: 计数必须来自真实总数 7: expected '0' to contain '7'
Tests  1 failed (1)
```

GREEN：

```
 ✓ frontend/apps/desktop/src/views/WorkbenchToday.startedCount.contract.test.ts (1 test)
 Test Files  1 passed (1)
      Tests  1 passed (1)
```

## 5. 门禁退出码

| 命令 | 结果 |
|---|---|
| `cd oa4rust && pnpm exec vitest run`（全量） | **EXIT=0**：`Test Files 347 passed (347)` / `Tests 2627 passed (2627)` |
| `cd oa4rust && pnpm typecheck` | **EXIT=0** |
| `node scripts/check-docs-integrity.mjs` | **EXIT=0** |

## 6. 改动文件

- `oa4rust/frontend/apps/desktop/src/views/WorkbenchToday.vue`（started 计数来源 + 注释）
- `oa4rust/frontend/apps/desktop/src/views/WorkbenchToday.startedCount.contract.test.ts`（新）
- 本 note
