# PR: oa4rust 恢复回退 + 分页/门面收敛 + 真库/盘点闭环（#570 后）

## 背景

- PR #570 已合入 `origin/main`（合入提交 `64a13e90d`，t1 核验）。`origin/main` 的 `ebd57bdb8`（`feat(laiyipao): 全站体验重构与内容诚实性收敛`）意外将此前已部署验证的 113 个 oa4rust 文件回退到旧状态（净删除 1755 行），导致前端 `pnpm typecheck` 直接失败、分页信封/视觉令牌/审批闭环/站内通知消费等修复丢失。
- 本 PR/分支在 `ebd57bdb8` 之上恢复并继续收敛：`e767581b0 restore(oa4rust): recover 113 oa files regressed by ebd57bdb8`（精确恢复，保持 laiyipao 变更不动）→ `8c98f670e fix(attendance): paginate filtered list handlers and harden desktop service facades` 等后续提交；本轮另含 t1/t3/t4/t5/t6/t7/t8 的修复、盘点与验证（见证据）。

## 恢复的关键闭环（第一批，e767581b0）

- 分页与数据真值：`unwrapPage`、`pageEnvelope.ts`、Pagination 未知总数、`WorkbenchTodo`/`ApprovalCcView`/`ApprovalDoneView`/`ContentReviewView`/`AttendanceApp` 的总数口径。
- 审批闭环：`oa-general-approval` 迁移 130、发起/补正/退回/撤回/终止同步取消在办任务、已办投影幂等、任务详情/流转记录真值。
- 站内通知消费：`message_assemble_communicate` `instant/notice/paging|unread/count|read`，`MessageCenterView`/`WorkbenchToday` 消费 `x_message_instant`。
- 视觉唯一令牌源：`o2-design.css`、`DataTable` 键盘语义、`AttendanceApp` `localPrompt`→`FormDialog`。
- 门面：`recycleService`、`calendarService`、`announcementService`、`settingsService`、`personalService`、`attendanceService`、`downloadFacade`、`resolveDownloadUrl`、密码错误中文化。

## 本轮新增（含第二批及后续收敛）

- 后端 `attendance`：抽取 `parse_page`，为 `list_check_in_records`、`list_schedule_rules`、`list_appeal_records` 增加 `page/size` 真 `LIMIT/OFFSET` 与同谓词独立 `COUNT(*)`；修正 `r597b_appeal_status_fix.rs` 调用签名；新增/修正 `tests/list_pagination.rs`（按 clamp 口径）覆盖两页无重叠、总数真实、非法参数收敛。`693b78dfa`/`a13cb086f`/`8c98f670e` 等提交进一步收敛页长/移动端过滤真实 COUNT 与门面。
- 后端 `calendar_assemble_control`：`event_list_filter` 去掉硬编码 `LIMIT 200`，支持 `page/size` 真分页与独立 `COUNT(*)`，保留管理员/非管理员可见性门；`sample` 语义明确为固定 10 条样例（`cdac621fe`，含真库契约）。
- 前端门面：`jpushService`、`logService`、`searchService` 统一经 `guardEnvelope` 拦截 HTTP 200 + `type:error`；`JPushApp`/`LogViewerApp`/`SearchApp` 零裸 `api.*`；同步契约与路由快照（补 `instant/notice/*` 三条真实注册路由）。`t3` 收口：`AttendanceApp.vue` 裸 `api.*` 全量收敛至 `attendanceService`（计数 0，`api` import 已删除），契约同步（`R611` LEAVE_ENDPOINT_RE、`R593` G7/G8 运行时桩/源码断言/反证改门面）。
- 后端活端点闭环（t5/t6/t7）：盘点审计 `docs/work/oa4rust/audits/2026-12-28-001-oa4rust-live-endpoint-inventory-audit.md`；correlation/sign 归属门 + `xupdateTime` 更新 + 读回、terminate_manage 下线入口定性、file upload / CMS / 消息等活端点分页与错误语义收敛（见 t6/t7 输出与审计 §2-§6）。
- t8 阻塞修复（`6a9331061`，仅 3 文件）：attendance `pagination_tests` 移至文件末尾（消除 `clippy::items_after_test_module`）+ 格式化；`processplatform_service_processing` `mark_outbox_worker_done` needless borrow 修复 + 格式化；`attendance_assemble_control` 真库 ignored 测试对齐真实门禁/归一化语义（`rule_list`=200 无 session 门禁、`rule_toggle`=401、`import_checkin_rows_dedups_and_batches` 清理/计数用 normalize 后小写 `u2-imp-user@p`）。

## 验证（真实执行；未把跳过当通过）

- t1（真库，容器化 PG16 + `rust:1.100.1-bookworm`，`DB_REQUIRED=1`）：`attendance` 17 passed、`calendar` 61 passed（无 SKIP）；CI/warnings-gate 根因已定位并记录（fmt/column-nullability/limit/seeded-route-scan/license/生成物漂移/attendance clamp 矛盾/calendar manager 500）。
- t8 attempt3（`6a9331061`，worktree 分支，PG `127.0.0.1:55435/oa4rust`；`DB_REQUIRED=1 CARGO_TARGET_DIR=D:\WORKSPACE\fakeToys\oa4rust\backend\target CARGO_INCREMENTAL=0 --offline`）：`cargo fmt --all -- --check` PASS；`cargo clippy --workspace --tests --offline -D warnings` PASS；`cargo check --workspace --tests --offline` PASS；`cargo test -p attendance_assemble_control --offline` 249 passed / 0 failed / 15 ignored（集成 23 passed）；`cargo test -p attendance_assemble_control --offline -- --ignored` 15 passed / 0 failed（含 `rule_list_route_accessible`、`rule_toggle_route_accessible`、`import_checkin_rows_dedups_and_batches`）；`cargo test -p calendar_assemble_control --offline` 61 passed（58+2+1，含 `event_filter_pagination_contract`）；`processplatform_assemble_surface` 定向 `dto_contract_narrow_projections_across_families_match_select` PASS + `surface_correlation_sign_min_closure_lands --ignored` PASS。
- t3（桌面）：`pnpm typecheck` 全绿（7 workspaces）；`pnpm --filter @oa4rust/desktop build` 成功；vitest 全量 2714 passed / 0 failed；biome lint 无新增违规；`domainFacades.ts` 216 方法/68 URL 字面量对照 `backend-registered-routes.fixture.ts` 全部命中。
- t5 盘点（静态+代码证据）：R=3,269 / O=3,256 / A=436 / E=15 / B=2,818 / D=0；501 原始 21/12 文件、生产 10 处、传播 39（LIVE 1=`POST /file/assemble/control/file/upload`）；`legacy_success` 原始 630/生产 617/89 文件，分页 70 处中页长冒充总数 36（LIVE 1=`attendance lib.rs:1809`）；HTTP 200+type:error 1,018（LIVE 92 路由/159 站点）；SKIPPED 772 / 66 个 `tests_generated.rs`（生成式占位，非生产 501）。

## 未完成 / 后续（诚实披露）

- 501 未清零：剩余项均有 owner/期限，见 `docs/work/oa4rust/audits/2026-12-28-001-oa4rust-live-endpoint-inventory-audit.md` §2.4（file upload PgBlobStorage 条件 501/随 #570 真库 CI；pp surface preview/html2+u2_att_download_response+correlation/sign/terminate_manage 下一迭代/能力缺口）。
- `legacy_success` 大面与 200+type:error 假成功（§4）未全量收敛；5 条 A−O spec 滞后路由（message notice paging/unread/read + pp processing approvers/startable）待补 OpenAPI。
- SKIPPED 772 条为 66 个 `tests_generated.rs` 生成式占位（非生产 501），不计为通过。
- t2 部署/P0 冒烟已标记完成但无结构化输出落盘；此前部署记录见 `docs/work/cross/ops/2026-12-27-001-testserver-redeploy-oa4rust.md` §14（占位符脱敏）与审计 §7.9；本 PR 未包含新的测试服部署凭据/域名/IP。CI 由 GitHub Actions 执行。
