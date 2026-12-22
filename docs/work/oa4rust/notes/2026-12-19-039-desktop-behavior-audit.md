# oa4rust desktop 逐页面行为审计（t485）

- 日期：2026-12-19
- 范围：`oa4rust/frontend/apps/desktop/src`（本 note 之外只改了 `StartedWorkView.vue` 与其契约测试）
- 口径：不把「页面能打开」当可用；按 t485 的五类行为判据逐页扫。

## 1. 页面清单（main.ts 32 条命名路由）

Login、AppShell、WorkbenchToday、WorkbenchTodo、MessageCenterView、ApprovalTodo、ApprovalDoneView、StartedWorkView、StartProcessView、DraftBoxView、ApprovalCcView、ApprovalTaskDetail、OrgDirectoryView、MyTeamView、PersonDetailView、AccountManagementView、ContentDocumentsView、ContentChannelsView、ContentReviewView、ContentFilesView、SearchApp、CollectView、RecycleApp、ContentDetailView、Personal、CalendarApp、AttendanceApp、Settings、JPushApp、AnnouncementAdmin、LogViewerApp、OAuthCallback。

## 2. 判据与扫描结果

扫描方式：脚本按函数体（大括号配对）检查，再逐条人工核对；**不按命名猜**。

| 行为类 | 判据 | 结果 |
|---|---|---|
| 静默失败 | `catch` 体为空 / 只有 console / 只 return 常量 | **0 条真缺陷**（2 处命中经核对是局部回退：ContentFilesView 的坏 JSON 错误体保留原文、ApprovalTaskDetail 的 URL 解析失败隐藏链接） |
| 加载态残留 | 函数里 `X.value = true` 但同函数无 `X.value = false` | **0 条** |
| 无防重（写路径无 busy） | 调用写门面且函数内无 busy/loading/saving/submitting 字段、也无重入守卫 | 初筛 6 条，人工核对后：ApprovalTaskDetail.saveChangedFormValues（外层 submit 有 submitting）、ContentDocumentsView.confirmWrite（`busyKey`）、ContentFilesView.onUpload（`busy`）、StartProcessView.uploadAttachment（`uploadingKey`）均已有守卫；**真缺陷 2 条**见下 |
| 假成功 | 无论结果都提示成功 | 未发现（写路径都是「服务端确认后才写成功文案」，如 StartedWorkView 的「未确认前不计为成功」） |
| 空态/错误态缺失 | 查询有 isLoading/isError 但模板无对应分支 | 未发现（抽查的列表页都有 AsyncState/EmptyState/错误条） |

## 3. 真缺陷与处置

### 已修（S/M）

- **StartedWorkView 撤回可重入**（`StartedWorkView.vue` `doRetract`）：确认框在首个 `await` 前关闭，但同一 tick 内的第二次点击（DOM 尚未重渲染）会再次进入，重复 `POST /work/v3/retract`。
  修法：加 `retractBusy` 旗标（进入即置位、`finally` 复位、`ConfirmDialog :busy`）。
  可证伪测试：`StartedWorkView.retract.contract.test.ts` 新增「⑤ 连点确认撤回只发一次撤回请求（防重）」。
  - RED 原文（未加守卫时）：`AssertionError: expected [ [ …(2) ], [ …(2) ] ] to have a length of 1 but got 2`，`Tests 1 failed | 4 passed`。
  - GREEN：`Tests 5 passed`。
  - 注入反证（删掉 `if (retractBusy.value) return`，SHA256 还原）：`× ⑤ …`、`Tests 1 failed | 4 passed`。

### 待办（M/L，未改）

- **MessageCenterView.markRead**（`MessageCenterView.vue:74`）：点「查看」每次触发已读 POST，无 in-flight 防抖；服务端幂等但会重复请求。M。
- **ContentReviewView 审核确认框**（`:140`）：`ConfirmDialog` 未传 `busy`，快速连点「确认执行」可能重复提交。M。
- **AccountManagementView 客户端分页**：首屏全量加载后再切片，数据量大时有性能问题。L。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm typecheck` | EXIT=0 |
| 定向 vitest `StartedWorkView.retract.contract.test.ts` | EXIT=0（5 passed） |
| 全量 `pnpm exec vitest run` | EXIT=0：356 files / 2656 tests passed |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

未碰 `.local.keys`，未 git add/commit/push。
