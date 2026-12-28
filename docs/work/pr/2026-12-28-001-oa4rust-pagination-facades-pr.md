## 背景

`origin/main` 的 `ebd57bdb8`（`feat(laiyipao): 全站体验重构与内容诚实性收敛`）意外将此前已部署验证的 113 个 oa4rust 文件回退到旧状态（净删除 1755 行），导致前端 `pnpm typecheck` 直接失败、分页信封/视觉令牌/审批闭环/站内通知消费等修复丢失。

本 PR 在 `ebd57bdb8` 之上分两批提交：
1. `e767581b0` `restore(oa4rust)`：精确恢复被回退的 oa4rust 修复（108 文件），保持 laiyipao 的全部改动不动。
2. `8c98f670e` `fix(attendance)`：在恢复后的基线上叠加本轮分页与领域门面收敛（13 文件）。

## 恢复的关键闭环（第一批）

- 分页与数据真值：`unwrapPage`、`pageEnvelope.ts`、Pagination 未知总数、`WorkbenchTodo`/`ApprovalCcView`/`ApprovalDoneView`/`ContentReviewView`/`AttendanceApp` 的总数口径。
- 审批闭环：`oa-general-approval` 迁移 130、发起/补正/退回/撤回/终止同步取消在办任务、已办投影幂等、任务详情/流转记录真值。
- 站内通知消费：`message_assemble_communicate` `instant/notice/paging|unread/count|read`，`MessageCenterView`/`WorkbenchToday` 消费 `x_message_instant`。
- 视觉唯一令牌源：`o2-design.css`、`DataTable` 键盘语义、`AttendanceApp` `localPrompt`→`FormDialog`。
- 门面：`recycleService`、`calendarService`、`announcementService`、`settingsService`、`personalService`、`attendanceService`、`downloadFacade`、`resolveDownloadUrl`、密码错误中文化。

## 本轮新增（第二批）

- 后端 `attendance`：抽取 `parse_page`，为 `list_check_in_records`、`list_schedule_rules`、`list_appeal_records` 增加 `page/size` 真 `LIMIT/OFFSET` 与同谓词独立 `COUNT(*)`；修正 `r597b_appeal_status_fix.rs` 调用签名；新增 `tests/list_pagination.rs` 覆盖两页无重叠、总数真实、非法参数收敛。
- 后端 `calendar_assemble_control`：`event_list_filter` 去掉硬编码 `LIMIT 200`，支持 `page/size` 真分页与独立 `COUNT(*)`，保留管理员/非管理员可见性门；`sample` 语义明确为固定 10 条样例。
- 前端门面：`jpushService`（32 处直连）、`logService`、`searchService` 统一经 `guardEnvelope` 拦截 HTTP 200 + `type:error`；`JPushApp`/`LogViewerApp`/`SearchApp` 零裸 `api.*`；同步契约与路由快照（补 `instant/notice/*` 三条真实注册路由）。

## 验证

- `cargo check --workspace --tests` 通过；`cargo test -p attendance --lib` 14/14 通过；`cargo test -p calendar_assemble_control --lib` 58/58 通过。
- `pnpm typecheck` 全通过；`pnpm exec vitest run --exclude 'e2e/**'` **406 文件 / 2714 用例全通过**；`pnpm --filter @oa4rust/desktop build` 成功。
- 本机 Docker daemon 未运行，真库集成测试（`DATABASE_URL=.../oa_e048_final`、`DB_REQUIRED=1`）本次未执行；`tests/list_pagination.rs` 在无库时自动跳过，CI 真库环境会实际执行。

## 未完成 / 后续

- `AttendanceApp.vue` 高级配置/游标族仍剩约 200 处 `api.*` 直连，需继续收敛到 `attendanceService`。
- 后端 `NotImplemented`（501）、`legacy_success`、`SKIPPED` 占位面的盘点与活端点闭环仍未完成；`calendar_assemble_control` 事件过滤新分页契约需在真库与测试服补契约/冒烟。
- 本 PR 未部署测试服；CI 9 项必需检查（含 `security-regression`）由 GitHub Actions 执行。
