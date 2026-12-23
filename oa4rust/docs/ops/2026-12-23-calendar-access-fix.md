# t155 日历访问门统一与可见性收紧

- 任务：t155（父任务 t151 日历审计；验收卡 t172 C 节）；执行者 oa-owner；基线 HEAD `6f7c8e4d8`。
- attempt：未记录（原台账未记录 attempt_id）。
- 日期：2026-12-23。
- 状态：已完成源码/测试/迁移修复，定向验证通过。

## 改了什么

| 文件 | 位置 | 改动 |
| --- | --- | --- |
| `backend/crates/calendar/src/lib.rs` | :17-19 | 新增 `CALENDAR_LIST_LIMIT = 50`、`CALENDAR_EVENT_PAGE_MAX = 100`。 |
| 同上 | :22-31 | 新增 `CalendarAccess { Read, Write }` 与内部 `OpenCalendar`。 |
| 同上 | :38-73 | 新增 `require_calendar_access(pool, session: Option<&Session>, calendar_id, access)`：SQL 精确为 `SELECT id, createor, is_public FROM CAL_CALENDAR WHERE id=$1 AND status='OPEN' AND deleted_at IS NULL`；无行统一 404；Read 公开直读、否则会话+属主/admin；Write 必须会话+属主/admin，公开日历非属主 403、私有非属主 404。 |
| 同上 | :75-96 | 新增 `authorize_calendar_owner`：空属主（遗留行）仅 admin；`deny_as_not_found` 把 Forbidden 折叠成 404。 |
| 同上 | :98-113 | 新增 `authorize_calendar_target`：target 仅允许空 / `person` / 本人；admin 例外。 |
| 同上 | :115-133 | `normalize_visibility`（PUBLIC/PRIVATE，缺省 PUBLIC）与 `normalize_status`（OPEN/CLOSED，其余 400）。 |
| 同上 | :271-272、:309-310 | `calendar_list_public` / `calendar_list_my` 增加 `deleted_at IS NULL` 与 `LIMIT`。 |
| 同上 | :358 | `calendar_get` 改走 Read 门 + `query_opt`（删除时并发 404）。 |
| 同上 | :463、:536 | `calendar_update` / `calendar_remove` 用 Write 门替换「createor 非空才校验」，并 `query_opt` + target 校验（update）。 |
| 同上 | :587 | `event_create` 先过目标日历 Write 门。 |
| 同上 | :662、:753 | `event_update` / `event_remove`：先取事件 → 对其 `calendar_id` 做 Write 门 → 事件 `createor` 属主门（空属主仅 admin）。 |
| 同上 | :796-808 | `event_list` 走 Read 门；`can_manage`（Write 成功）或事件创建者可见 PRIVATE，其余只见 PUBLIC；`LIMIT $4`。 |
| `backend/crates/calendar/src/security_gate_tests.rs` | :144-290 helpers；:290、:347、:429、:498、:600、:709、:784 | 新增 7 个 RED→GREEN 用例（见验证）；旧 `calendar_writes_require_owner` 的私有日历非属主断言由精确 `Forbidden` 改为精确 `NotFound`（统一防枚举，强度不变，:47/:67 附近）。 |
| `backend/crates/calendar/tests/t210_null_event_times.rs` | :66-72 | 为事件补种子日历（新 Write 门要求事件挂真实日历）；NULL 时间断言不动。 |
| `backend/crates/calendar_assemble_control/tests/is_public_null_safety.rs` | :74-82 | 两处 `INSERT INTO cal_calendar` 补 `createor`（迁移 129 后 NOT NULL）。 |
| `backend/tests/r602_event_list_idor_contract.rs` | :161-168 | SQL 版非属主由 403 改断言 404（注释说明 t155 收紧；ORM 版仍 403 未动）。 |
| 同上 | :241-256 | 源码守卫由单段改为三段独立断言：`FROM CAL_EVENT WHERE calendar_id = $1 AND status = 'OPEN'`、`COALESCE(visibility, 'PUBLIC') <> 'PRIVATE'`、`ORDER BY start_time ASC LIMIT $4`（强度高于原单段）。 |
| `backend/migrations/129_backfill_calendar_createor_not_null.sql` | 全文 | 回填 `cal_calendar.createor`（createor→creator_person→creator→''）与 `cal_event.createor`（createor→creator_person→creator→所属日历 createor→''），随后两表 `SET NOT NULL`。 |
| `backend/migrations/129_backfill_calendar_createor_not_null_rollback.sql` | 全文 | 仅 `DROP NOT NULL`（不回滚数据回填）。 |

## 为什么

依据 t151 审计（H1：event_create/event_list 完全跳过日历归属，calendar_update/remove 仅 createor 非空才校验；M1：错误码不一致可枚举；M2：空属主遗留行绕过；M3：target 可伪造共享归属；L1：列表无上限；L2：PRIVATE 事件从不被过滤；L3：status/visibility 无白名单）与 t172 验收卡 C0-C6。统一门放在 calendar SQL 版；同源 ORM 版 `calendar_core_entity` 由 t156 负责，本任务不动。

决策：私有资源「存在但无权」统一 404（防枚举）；公开日历 Write 非属主 403（资源本身公开，404 无意义）；事件列表不加 total 字段以保持 r597a/r602 断言的数据形状，分页上限由 SQL LIMIT 保证。

## 怎么验证

- RED 基线（旧代码，容器 `oa4rust-t8-fixed`，`docker exec -w /work/backend ... cargo test -p calendar --lib security_gate_tests -- --nocapture`）：7 个新用例按断言失败、旧用例 1 passed。
- GREEN：同一命令 8/8 passed。
- 全 crate：`cargo test -p calendar -p calendar_core_entity -p calendar_assemble_control` → 15 + 1 + 1 + 58 + 1 + 22 passed，0 failed（DB 可用，无 SKIP）。
- 编译门：`cargo check -p shared_http -p calendar -p calendar_core_entity -p calendar_assemble_control -p organization_assemble_express` → Finished。
- 契约回归：`cargo test --test r602_event_list_idor_contract --test r597a_calendar_idor_contract` → r602 3/3、r597a 4/4 passed。
- 迁移：主库手工应用 129 → `cal_calendar.createor`/`cal_event.createor` notnull=true；跑 rollback → notnull=false；再应用 → notnull=true。r597a/r602 的 scratch 库从空库跑全量迁移（含 129）并通过矩阵。
- `git diff -U0` 检查：没有删除 `#[tokio::test]` / `async fn` / `assert` 行（仅替换断言文本与注释）。

## 结果

t172 C0-C6 全部覆盖：helper 与矩阵、calendar get/update/remove、event create/update/remove/list、status/visibility 白名单、target 校验、统一 404、分页上限；遗留属主列已回填并 NOT NULL。

## 遗留风险

- 同源 ORM 版 `calendar_core_entity` 仍是旧口径（403、无可见性过滤），待 t156。
- `check_token_threshold` 失败即放行（fail-open），t151 已记，未在本任务改。
- 其他模块 admin 判定仍为 `p.unique_id = $1 OR p.id = $1`（t131 已知同型缺陷）。
- `cal_event.start_time/end_time/status/visibility` 仍可空；t210 覆盖前两者，status/visibility 已按 Option 兜底读取。
- `require_owner` 大小写不敏感比较（t151 Medium 项）未改。
- PRIVATE 事件仅日历管理者或事件创建者可见；若业务需要「共享给参与者」，需后续定义参与关系。
- `calendar_assemble_control` 的控制台日历列表未纳入本次访问门（另一路由/另一源表）。
