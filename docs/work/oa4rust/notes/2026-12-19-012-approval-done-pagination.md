# oa4rust 前端逐页可用性排查 round2：我已办理分页缺口（t391）

- 日期：2026-12-18
- 范围：`oa4rust/frontend/apps/desktop/src/`（未动后端、未碰 `processplatform_service_processing`、未碰 `packages/apis` 导出）
- 路由清单：`main.ts` 共 32 条命名路由（`path`/`name` 解析）。t370 已查：WorkbenchToday、ApprovalTodo、ApprovalCcView、ApprovalTaskDetail、ContentFilesView、CollectView、Settings(AdminSettings)、JPushApp。
- 本轮新查 6 页：WorkbenchTodo、MessageCenterView、DraftBoxView、ApprovalDoneView、ContentReviewView、MyTeamView。

## 1. 逐页证据表（入口 → 端点 → loading / empty / error / success）

| 页面 | 入口（file:line） | 端点 | loading | empty | error | success / 反馈 | 结论 |
|---|---|---|---|---|---|---|---|
| WorkbenchTodo | `views/WorkbenchTodo.vue:6` | `workbenchService.getMyTodos`（:68） | `AsyncState :27` | `EmptyState :28` | `loadError :79` | 分页 `:50`，page/pageSize 进 queryKey `:66`，筛选/排序 `:80-89` | 无缺口 |
| MessageCenterView | `views/MessageCenterView.vue:6` | `unreadCount :42`、`listRecentMessages :44`、`markMessageRead :65` | `:23` | `:25` | 错误条 `:9-10`、`:24`、标记已读错误 `:72` | 标记已读后 invalidate `:69-70` | 无阻断缺口；观察：`查看` 无 in-flight 防抖（:59-60） |
| DraftBoxView | `views/DraftBoxView.vue:131` | `draftService.listMine :27`、`remove :116` | `AsyncState :137` | `:143` | `loadError :36`、`writeError :134` | 删除二次确认 + busy `:107-126`、成功提示 `:135` | 无缺口 |
| **ApprovalDoneView** | `views/ApprovalDoneView.vue:5` | `approvalTaskService.listDone`（:93 写死 1,20） | `AsyncState :29` | `EmptyState :30` | `loadError :99` | 流转日志 `:101-105` | **缺口：分页端点只取第 1 页，第 21 条起永远不可见，无分页控件** |
| ContentReviewView | `views/ContentReviewView.vue:79` | `listForReview :19`、`review :54` | `AsyncState :82` | `:102` | `loadError :33`、审核错误 `:137` | 审核成功提示 `:136`、二次确认 `:69-70` | 无阻断缺口；观察：`ConfirmDialog :140` 未传 busy，连点可重复提交 |
| MyTeamView | `views/MyTeamView.vue:5` | `teamMembers :115`、写操作 `:214-224`、出勤 `:254` | `AsyncState :28/:83` | `:29/:48/:84` | `:154/:257`、写失败原文 `:229-239` | 写操作二次确认 + busy `:207-242`、成功 notice `:217-224` | 无缺口 |

## 2. 选中的缺口：我已办理只加载第一页

**证据**：
- `views/ApprovalDoneView.vue:93`：`approvalTaskService.listDone(1, 20)` 写死。
- 门面 `packages/apis/src/domainFacades.ts`：`listDone: (page = 0, size = 20) => api.get(\`${SURFACE}/taskcompleted/list/my/paging/${page}/size/${size}\`)`（分页端点）。
- 模板里没有任何分页控件（改动前无 `Pagination`），用户无法翻到第 21 条以后的已办记录。

**修复**（`views/ApprovalDoneView.vue`）：
- 新增 `page = ref(1)`、`pageSize = ref(20)`，queryKey 改为 `computed(() => ['r16','approval','done',page.value,pageSize.value])`。
- `queryFn` 改为 `listDone(page.value, pageSize.value)`，并返回 `{ rows, total }`：总数取 legacy 信封的顶层 `count`（回退 `data.count` / `total`，再回退本页行数）。
- 模板新增 `<Pagination :page :page-size :total @update:page @update:page-size>`；`onPageChange` / `onPageSizeChange`（换每页条数回第 1 页）。
- 过滤器/排序仍在前端对当前页生效（保持不变）。

## 3. RED → GREEN

新增 `views/approvalDonePaging.contract.test.ts`（jsdom + `vi.mock`，与 R46 同款运行时挂载）：
- 首屏请求 `/taskcompleted/list/my/paging/1/size/20` 且显示「共 42 条」（信封 count）。
- 点「下一页」后 queryKey 为 `['r16','approval','done',2,20]`，再执行 queryFn 会请求 `/paging/2/size/20`。
- 改「每页条数」为 10 后 queryKey 为 `[...,1,10]`（回第 1 页）。

RED（把 `ApprovalDoneView.vue` 临时还原成 HEAD 版本，随后还原、SHA256 一致）：
```
× 首屏请求第 1 页，并用信封 count 显示总数
× 点下一页：queryKey 与真实请求都推进到第 2 页
× 改每页条数：回到第 1 页并按新 size 请求
Tests  3 failed (3)         exit 1
```
GREEN（修复后）：
```
✓ frontend/apps/desktop/src/views/approvalDonePaging.contract.test.ts (3 tests)
Test Files  1 passed (1)
Tests  3 passed (3)         exit 0
```

## 4. 验证命令与退出码

| 命令 | 退出码 |
|---|---|
| `cd oa4rust && pnpm typecheck` | EXIT=0 |
| `cd oa4rust && pnpm exec vitest run apps/desktop/src/views/approvalDonePaging.contract.test.ts apps/desktop/src/views/R16.approvalDone.contract.test.ts apps/desktop/src/views/R615.approvalDoneReadable.contract.test.ts` | EXIT=0（R16 10 passed、R615 9 passed、新测试 3 passed） |
| `cd oa4rust && pnpm exec vitest run apps/desktop/src/views/R46.approvalDoneFields.contract.test.ts` | ①当前红：`顶层键被改 systemAdmin: systemAdminService` —— 原因是并发任务 t384 正在改 `packages/apis/src/domainFacades.ts`（工作树 M），与本改动无关；②③ 绿 |
| `node scripts/check-docs-integrity.mjs`（仓库根） | EXIT=0 |

## 5. 限制

- 没有真起后端 + 浏览器点页面；证据来自源码逐段阅读 + jsdom 组件测试。
- R46 ① 的失败是并发工作树造成的，未去修（`packages/apis` 归 t384）。
- 只查了 6 页（t370 未深入的页面里选了规模适中、可完整读完的 6 个）。
