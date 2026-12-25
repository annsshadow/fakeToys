# t563 attendance 员工配置列表与月度人员统计读门

## 元数据（6 项）

- 任务: t563（attempt 5，修 t557 F1/F2）
- 日期: 2026-12-24
- 状态: 已修复（真库 RED→GREEN + 定向回归全绿）
- 范围: 仅 `oa4rust/`（attendance_assemble_control + shared_http 中间件 + 本台账）
- 提交: 追加提交（不改写历史提交）
- 关联: t557 巡检、t564 独立验收

## 依据

t557 只读巡检指出两处无 Session 读面：

- F1：`oa4rust/backend/crates/attendance_assemble_control/src/lib.rs:2113`
  `attendanceemployeeconfig_list_all`（`routes.rs:120` `GET /attendance/assemble/control/attendanceemployeeconfig/list/all`）
  无 Session 全表导出 `x_attendance_employee_config` 的 `id/person_id/config_data/creator/create_time`；
  `lib.rs:4820` `attendanceemployeeconfig_delete` 的「无门」描述经现码复读已过期
  （已由 `delete_admin_record` `lib.rs:4256` 做 `require_admin` + 单条 DELETE）。
- F2：派发文案点名的 `attendancestatisticshow_list` / `list_next` 经复读已由 t109 修为
  `require_session` + `detail_person_scope`（`lib.rs:3196-4054` 共 22 个 handler）；
  真实无门读面是四个钉钉/企微月度人员统计端点：
  `dingdingstatistic_person`（`lib.rs:7106`）、`dingdingstatistic_person_unit`（:7122）、
  `qywxstatistic_person`（:7247）、`qywxstatistic_person_unit`（:7263），
  经 `stat_person_month_query`（:6907）与 `stat_row_to_value` 返回 `o2User` 姓名及
  `lateTimes`/`absenteeismTimes` 等个人考勤统计。同族两个 unit 聚合读端
  `dingdingstatistic_unit`/`qywxstatistic_unit` 亦无门，一并按 Session 收口。

匿名可达性由两处公开面共同造成：
`oa4rust/backend/crates/shared_http/src/middleware/constants.rs:494-495`
`AUTH_EXEMPT_PREFIXES` 前缀豁免（auth_middleware 早退且不插 Session），
以及 `rbac.rs:425/429` 的 `PermissionLevel::Public`（长前缀覆盖 `rbac.rs:326/329`）。

## 改动

- `oa4rust/backend/crates/attendance_assemble_control/src/lib.rs`：
  - `attendanceemployeeconfig_list_all` 增加 `Option<Extension<Session>>` +
    `require_session`，SQL 追加 `WHERE {owner_scope(&["creator", "creator_person"], "$1")}`：
    本人 OR admin 可读全量，其余登录用户只见自身创建行，匿名 401。
  - `stat_person_month_query` 增加 `owner_scope: Option<&str>` 参数与
    `AND ($5 = '' OR o2_user = $5)` 过滤；四个 person 读端 `require_session` +
    `detail_person_scope`（admin→None 全公司，非 admin→Some(本人)），
    两个 unit 读端 `require_session`。
- `oa4rust/backend/crates/shared_http/src/middleware/constants.rs` / `rbac.rs` /
  `security.rs`：移出 dingdingstatistic、qywxstatistic 两条匿名豁免前缀，
  rbac 降为 `Authenticated`；`readonly_batch_queries_stay_exempt` 移除对应断言并反证不可匿名。
- `oa4rust/backend/crates/attendance_assemble_control/src/tests_u2.rs`
  / `tests_u2_legacy.rs`：同步直调签名的 Session 扩展与匿名 401 期望。
- `oa4rust/backend/crates/attendance_assemble_control/tests/t563_attendance_gate_contract.rs`：
  新增真库回归契约（匿名 401、他人 200 且不含 canary、本人/admin 200 且含自身行、
  非 admin DELETE 403 且行不变、admin DELETE 200）。

## 验证（隔离真库）

隔离 `postgres` + Rust 容器，迁移全量应用，真库 `DB_REQUIRED=1`：

- RED（HEAD 版实现 + 新契约）：2 failed / 0 passed；匿名
  `attendanceemployeeconfig/list/all` 返回 200 + `{"personId":"t563-owner"}`；
  匿名 `dingdingstatistic/person/...` 返回 200 + `"o2User":"t563-owner","lateTimes":7`。
- GREEN（补丁版）：`--test t563_attendance_gate_contract` 2 passed / 0 failed / 0 ignored；
  `cargo test -p attendance_assemble_control --lib` 249 passed / 0 failed / 15 ignored；
  `cargo test -p shared_http --lib middleware` 77 passed / 0 failed / 0 ignored；
  `cargo check --workspace --lib` 全绿；
  `cargo clippy -p attendance_assemble_control -p shared_http --all-targets -- -D warnings` 0 警告；
  `rustfmt --edition 2024 --check` 全部改动文件 0 差异。
- 说明：`cargo check --workspace --tests` 另有一条既不属本任务也不由本补丁引起的
  既有失败（`crates/processplatform_service_processing/tests/nullable_create_time.rs:76`
  `work_list` 少传 Session 参数），本任务未修改该 crate；全工作区 lib 已全绿。

## 结果

F1 与 F2 真实缺口均已收口，匿名 401、非 admin 仅自身、admin 全量与 admin 删除门在真库均实证。
派发文案中两处已修项（delete 门、statisticshow 族 22 handler）经复读确认无需改动，已由新契约固化。

## 遗留风险

- 同区 `attendanceschedulesetting_list_all`（`lib.rs:2247` 附近）仍无 Session 全表读，
  不在 t563 范围，建议另立卡收口。
- `attendanceemployeeconfig_list_all` 的 SQL 仅投影 `id/person_id/config_data/creator/create_time`，
  `config_data` 在此别名中为空串；但同表 `attendanceemployeeconfig_id` 可读 `config_data`，
  已使用 `owner_scope(&["creator","creator_person"])` 同口径把守。
- 历史行若 `creator`/`creator_person` 均为空，则仅 admin 可见（fail-closed），不影响写入侧。
- 非 admin 访问 `person/{other}/{year}/{month}` 得到 200 空数组（而非 403），
  与前端 `AttendanceApp.vue` 以 `id='0'` 拉取自身统计的用法兼容；若后续要求显式 403，
  可在 handler 层对「指定他人且非 admin」单独返回 Forbidden。
