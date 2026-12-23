# t159 ORM 版日历属主与可见性修复

- 任务：t159（父任务 t151 日历审计；t156 同源 ORM 审计；验收卡 t172 D 节）；执行者 oa-owner；基线 HEAD `4a2203274`。
- attempt：未记录（原台账未记录 attempt_id）。
- 日期：2026-12-23。
- 状态：已完成源码/测试修复，定向验证通过。

## 改了什么

| 文件 | 位置 | 改动 |
| --- | --- | --- |
| `backend/crates/shared/src/calendar_access.rs` | 全文（新） | 抽公共 helper：`CalendarAccess { Read, Write }`；`CALENDAR_LIST_LIMIT = 50`、`CALENDAR_EVENT_PAGE_MAX = 100`；`CALENDAR_BY_ID_SQL`（`CAL_CALENDAR` 打开行）与 `X_CALENDAR_BY_ID_SQL`（`x_cal_calendar`，谓词相同仅表名不同）；`calendar_visible` / `calendar_writable`（空属主仅 admin）；`owner_matches`（trim + lowercase，空串不匹配）；`calendar_target_allowed`；`normalize_visibility`（PUBLIC/PRIVATE）；`normalize_status`（OPEN/CLOSED，其余 400）。 |
| `backend/crates/shared/src/lib.rs` | :46 | 声明 `pub mod calendar_access;`。 |
| `backend/crates/calendar/src/lib.rs` | :17-21 | 改为 `pub use shared::calendar_access::{...}` 并复用 `CALENDAR_BY_ID_SQL`、`calendar_target_allowed`、`normalize_*`；删除本地重复常量/枚举/归一化函数（SQL 版行为不变）。 |
| 同上 | :42、:96 | `require_calendar_access` 改用共享 SQL 常量；target 校验改用共享 helper。 |
| `backend/crates/calendar_core_entity/src/lib.rs` | :72-84 | `require_owner` 改用 `calendar_writable`（trim+小写，空属主仅 admin），与 API 版统一（O5）。 |
| 同上 | :86-103 | 新增 `authorize_calendar_owner`：保留字面 `require_owner(&db.0, &owner, &actor)`（r602 源码守卫），`deny_as_not_found` 把 Forbidden 折叠 404。 |
| 同上 | :105-143 | 新增 `require_calendar_access(db, session: Option<&Session>, calendar_id, access)`：`query_one_raw` + `X_CALENDAR_BY_ID_SQL`；无行 404；Read 公开匿名直读、私有需会话且非属主 404；Write 必会话，公开非属主 403、私有非属主 404。 |
| 同上 | :145-163 | 新增 `authorize_calendar_target`（空/person/本人，admin 例外）。 |
| 同上 | :249-262 | `calendar_list_public` 增加 `deleted_at IS NULL` 与 `CALENDAR_LIST_LIMIT`（O4/L5）。 |
| 同上 | :294-320 | `calendar_list_my` 谓词改用共享 `CALENDAR_READ_PREDICATE`（含 `target = $2`）并加 `LIMIT` 常量（O3/L5）。 |
| 同上 | :384-389 | `CALENDAR_READ_PREDICATE` 增加 `target = $2`，与 SQL 版一致；admin EXISTS 不变。 |
| 同上 | :392-410 | `calendar_get` 改 `Option<Extension<Session>>` + Read 门 + `query_opt`；缺失/关闭/私有非属主统一 404（O1/O2，不再返回 HTTP 200 错误信封）。 |
| 同上 | :460-470 | `calendar_create` 插入前校验 target（L3）。 |
| 同上 | :523-540 | `calendar_update` 先过 Write 门，target 变更时校验 target（L3）。 |
| 同上 | :602-613 | `calendar_remove` 先过 Write 门（原 require_owner 由门内属主判定覆盖）。 |
| 同上 | :655-666 | `event_create` 先过目标日历 Write 门（M1），visibility 白名单（L2）。 |
| 同上 | :742-789 | `event_update`：日历 Write 门 + 事件属主门；未传时间直接沿用库值（原 `NaiveDateTime → String → parse` 往返必失败）、status/visibility 白名单（L4）。 |
| 同上 | :848-868 | `event_remove`：同口径日历 Write 门 + 事件属主门。 |
| 同上 | :900-951 | `event_list_by_calendar`：Read 门（M2）；管理权者可看全部，其余人只见 PUBLIC（或 NULL）与自己创建的 PRIVATE（M3）；`LIMIT CALENDAR_EVENT_PAGE_MAX`，响应增加 `total`（O6）。 |
| `backend/crates/calendar_core_entity/src/security_gate_tests_t159.rs` | 全文（新） | 11 个数据库门控用例：`calendar_core_get_missing_is_404`、`get_public_allows_anonymous`、`require_owner_normalizes_identity`、`list_public_excludes_deleted`、`list_my_includes_target_shared`、`foreign_private_is_uniform_404`、`event_create_requires_calendar_write`、`event_list_closed_or_missing_is_404`、`event_list_filters_private_visibility`、`event_update_status_whitelist`、`create_target_not_spoofable`；每用例独立前缀 `t159-<tag>-` 便于并行清理。 |
| `backend/crates/calendar_core_entity/src/tests.rs` | :54-70 | 匿名 `calendar_get` 旧断言 401 改为 500（公开读允许匿名，mock 库连接失败；断言改名 `test_calendar_get_anonymous_reaches_db`；真实库的 404/公开可读由 t159 用例覆盖）。 |
| `backend/tests/r597a_calendar_idor_contract.rs` | :210-213 | ORM `list/my` 对 target 共享的现状断言由「不含」改为「含」，与 SQL 版及 `CALENDAR_READ_PREDICATE` 对齐（任务书 O3 允许，强度不降：仍断言 public-cal 含、bob-cal 不含）。 |
| `backend/tests/r602_event_list_idor_contract.rs` | :204-207 | ORM 版 bob 读 alice 私有事件由断言 403 改为 404，对齐 t155 的「私有资源存在但无权统一 404」策略（更严，不削弱）。 |

## 为什么

依据 t156 同源 ORM 审计（M1 event_create 不查日历归属；M2 event_list 对缺失/关闭日历静默放行；M3 PRIVATE 事件从不被过滤；L1 calendar_get 用 403 + HTTP 200 错误信封；L2 visibility 无白名单；L3 target 可伪造；L4 event status 任意；L5 ORM 分页上限与 API 不一致；O1-O6 见任务书）与 t172 验收卡 D 节。ORM 版此前只对「私有日历」做属主判断，且 require_owner 精确比较会话身份，公开日历事件可被任意登录用户写入他人日历。

决策：
- helper 下沉到 `shared`，SQL 版与 ORM 版共用一份可见性/权限语义，避免两版再次漂移。
- 私有资源「存在但无权」统一 404（防枚举）；公开日历 Write 非属主 403（资源本身公开，404 无意义），与 t155 相同。
- `list/my` 的 target 共享语义与 SQL 版对齐（R597a 现状断言相应更新并说明）。
- ORM 的 `actor_is_admin` 仍是 `p.unique_id = $1 OR p.id = $1`，属 t131 已知同型缺陷，本任务不动。

## 怎么验证

- RED：新用例最初 10 failed / 1 passed（`event_update_status_whitelist` 因未传时间触发 400 假通过），修正断言后 11 failed / 0 passed。
- GREEN：容器 `oa4rust-t8-fixed` 内 `cargo test -p calendar_core_entity security_gate_tests_t159` → 11/11 passed。
- 全 crate：`cargo test -p calendar_core_entity` → 33 passed（含原有 b70/tests/tests_generated）。
- SQL 版回归：`cargo test -p calendar -p shared` → 15 + 1 + 1 + 57 passed。
- 编译门：`cargo check -p shared -p calendar -p calendar_core_entity -p calendar_assemble_control` → Finished。
- 契约回归：`cargo test -p oa4rust --test r597a_calendar_idor_contract --test r602_event_list_idor_contract` → r597a 4/4、r602 3/3 passed。

## 结果

t172 D 节的项目全部覆盖：helper 复用、event_create/event_list/get 门、统一 404、属主归一化、list/public deleted_at、target 共享、visibility 过滤、status 白名单、分页常量与 total。SQL 版与 ORM 版现在共用同一权限语义。

## 遗留风险

- ORM `actor_is_admin` 仍为 `p.unique_id = $1 OR p.id = $1`（t131 已知同型缺陷，跨模块统一修复）。
- `calendar_list_public` / 事件列表响应仍返回 `createor` 与 `target` 字段（L2 信息暴露），改变响应形状需前端同步。
- `cal_event.status/visibility` 仍可空，代码按 NULL 视为公开兜底读取；未做 NOT NULL 回填。
- ORM 的 `calendar_update` 未提供字段时沿用库值；时间字符串格式与 SQL 版仍有细微差异（NaiveDateTime Display）。
- target 共享是「日历可见」，事件级 PRIVATE 过滤仍只看事件创建者；如需「共享给参与者」需定义参与关系。
