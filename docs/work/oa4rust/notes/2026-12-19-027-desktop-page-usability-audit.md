# oa4rust 桌面端逐页面可用性排查（t422）

- 日期：2026-12-19
- 范围：`oa4rust/frontend/apps/desktop/src`（只读排查；本 note 之外无源码改动）
- 去重：转办已接（t418）、终止按钮已接（t415）、退回/rollback/assignment v2 空壳已有契约提案（`2026-12-19-026-approval-actions-return-transfer.md`）、ApprovalDone 分页（t391）、t370 已查 8 页。

## 1. 页面盘点（main.ts 32 条命名路由）

Login、AppShell、WorkbenchToday、WorkbenchTodo、MessageCenterView、ApprovalTodo、ApprovalDoneView、StartedWorkView、StartProcessView、DraftBoxView、ApprovalCcView、ApprovalTaskDetail、OrgDirectoryView、MyTeamView、PersonDetailView、AccountManagementView、ContentDocumentsView、ContentChannelsView、ContentReviewView、ContentFilesView、SearchApp、CollectView、RecycleApp、ContentDetailView、Personal、CalendarApp、AttendanceApp、Settings、JPushApp、AnnouncementAdmin、LogViewerApp、OAuthCallback。

## 2. 逐类核对方法与结果（每条给判据与证据位置）

| 类别 | 判据（可复现） | 结果 |
|---|---|---|
| 按钮 → handler 是否有定义 | 模板 `@click/@submit/@change` 的标识符必须在 `<script>` 里有 `function/const` 定义 | **0 处未定义** |
| 按钮是否真的绑了动作 | `<button>` 标签必须含 `@click`/`@submit`/`type="submit"` | **0 处死按钮**（唯一命中 LogViewerApp.vue:65 是 `>=` 里的 `>` 造成的正则误报，实际有 `@click="nextPage"`） |
| 导航目标是否存在 | `<router-link to>` 与 `router.push(...)` 字面量必须匹配 main.ts 路由（含 `:param`）；拼接前缀按模式匹配 | **0 处死链**（ApprovalTodo:26/35、MyTeamView:40、ContentReviewView:113、SearchApp:160、ContentDetailView:163、ApprovalCcView:32 都匹配 `/approval/detail/:id` 等模式；`backTarget`/`card.to`/`detailPath(row)` 是变量，已人工确认由函数生成合法路径） |
| 视图调用的门面方法 → 后端路由是否存在 | 解析 domainFacades/index.ts 的「对象→方法→api 路径」与后端全部 `.route(...)` 对账（t373 同法：前端 771 vs 后端 3283） | **0 处「视图用了但后端无」**（242 条前端-only 全部是视图不用的死包装，已在 t373 记录） |
| 分页端点是否只取第一页 | 视图里 `listXxx(1, 20)` 且无 Pagination | **0 处新问题**（t391 已修 ApprovalDoneView；WorkbenchToday.vue:76 只用于取总数字段，见 §3 M-1） |
| 写操作成功后是否刷新 | 含写门面调用（create/update/delete/save/submit/…）的函数必须有 invalidate/refetch/load | **0 处** |
| 错误是否被吞 | catch 体为空、或只有 console、或只 `return ''`（去注释后判） | **2 处命中，均非缺陷**：ContentFilesView.vue:74 是非 JSON 错误体解析的局部回退（外层 catch :79-81 会 `describeFailure` 并显示）；ApprovalTaskDetail.vue:268 是 URL 解析失败时隐藏链接（有注释说明） |
| 表单校验 / 错误回填 | 人工抽查 StartProcessView、ContentReviewView、ContentFilesView、Personal 的提交分支 | 均有前端校验 + 服务端 message 回显 |

## 3. 分级清单

### S（明确 bug，本轮 0 条）

没有找到 S 级：上述 8 类判据（死按钮/未定义 handler/死链/接口缺失/分页丢失/成功后不刷新/错误吞掉/表单无回填）逐类为 0。

### M（建议派单）

- **M-1** `views/WorkbenchToday.vue:76`：待办卡用 `listMyTodos(1, 20)` 取总数，若信封缺 `count` 会回落到当前页行数（≤20）作为总数。已有注释说明「绝不把 rows.length 冒充总数」，但缺少 total 时仍会显示 20。建议改为后端 count 缺失时显示「≥20」或占位。
- **M-2** `views/ContentReviewView.vue`：审核动作的 `ConfirmDialog`（:140）未传 `busy`，快速双击「确认执行」可能重复提交（后端有幂等/状态机但不是所有路径都有）。同页 `doReview → review` 的 in-flight 无按钮禁用。
- **M-3** `views/MessageCenterView.vue:59-60`：`openDetail` 每次点击都触发 `markRead`，无 in-flight 防抖；重复点击会产生重复 POST（后端 updated 计数幂等，但浪费请求）。
- **M-4** `views/AccountManagementView.vue`：分页是在已加载全量上的客户端切片，数据量大时首屏全量加载（性能类）。

### L（记录即可）

- `views/ApprovalDoneView.vue`：办理结果筛选控件被刻意禁用（数据源不提供结果），已有说明文案。
- 全局：`packages/apis` 里大量死包装（t373/t384 已记录），不影响页面。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| `pnpm exec vitest run apps/desktop/src/views/ApprovalTaskDetail apps/desktop/src/views/ContentReviewView apps/desktop/src/views/MessageCenterView apps/desktop/src/views/DraftBoxView` | EXIT=0（Test Files 2 passed / Tests 7 passed；本轮未改源码，作为关联契约回归） |
| `pnpm typecheck` | EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

未改后端、未碰 `.local.keys`、未 git add/commit/push。
