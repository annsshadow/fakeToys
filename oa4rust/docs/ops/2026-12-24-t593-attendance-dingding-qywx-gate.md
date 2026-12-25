# t595 attendance 钉钉/企微打卡明细与同步记录读门

## 元数据（6 项）

- 任务: t595（attempt 2，修 t593-N1）
- 日期: 2026-12-24
- 状态: 已修复（真库 RED→GREEN + 定向回归全绿）
- 范围: 仅 `oa4rust/backend/crates/attendance_assemble_control/` 与本台账
- 提交: 追加提交（不改写历史提交）
- 关联: t593 只读巡检 N1

## 依据

t593 报告（HEAD `0546ca26c`）N1：`oa4rust/backend/crates/attendance_assemble_control/src/lib.rs:6667-6748`
`ddqy_attendance_list_next` 无 Session、无归属过滤，`body.user` 只是可选过滤；
wrappers `dingding_attendance_list_next`（`:7071-7077`，`routes.rs:264` PUT
`/attendance/assemble/control/dingding/attendance/list/{id}/next/{count}`）与
`qywx_attendance_list_next`（`:7222-7228`，`routes.rs:273`）共用这个 helper，
任意已登录非 admin 可翻全库打卡明细。同族 `dingding_sync_list`（`:7064-7068`，
`routes.rs:263` GET）与 `qywx_sync_list`（`:7217-7219`，`routes.rs:272`）→
`ddqy_sync_list`（`:6602-6665`）也无 Session；同族写 `ddqy_sync_start` 已有
`require_admin_opt`（读写不对称）。

口径：`ddqy_attendance_list_next` 沿用 t563 的 `require_session` +
`detail_person_scope`（admin→None 全公司，非 admin→Some(person_unique)），
非 admin 只能本人、显式点名他人 403。`x_attendance_sync_record` 表无 creator /
归属列（DDL 076），同族 `sync/start`、`delete/all` 均为管理员档 ⇒ sync/list
同收 `require_admin_opt` 管理员档（匿名 401、非 admin 403、admin 200）。

前端调用方复核：`oa4rust/frontend/apps/desktop/src/views/AttendanceApp.vue:883-898`
的 `loadAttOrg` 在 Promise.all 里调 `dingding/sync/list` 与 `qywx/sync/list`
（无 admin 前置判断）；未发现 `attendance/list/{id}/next/{count}` 的其它前端调用方。

## 改动

- `oa4rust/backend/crates/attendance_assemble_control/src/lib.rs`：
  - `ddqy_attendance_list_next` 增 `session: &shared::session::Session` 参数，
    `let scope = detail_person_scope(pool, session).await;`，并引入
    `user_filter`：`None => filter_user`；`Some(me)` 时若 `filter_user` 非空且
    ≠ me 返回 `AppError::Forbidden`，否则取 me；SQL `$1` 绑定改用 `user_filter`。
  - `dingding_sync_list` / `qywx_sync_list` 增
    `session: Option<Extension<shared::session::Session>>` +
    `require_admin_opt(&pool, session.as_deref()).await?;`。
  - `dingding_attendance_list_next` / `qywx_attendance_list_next` 增
    `session: Option<Extension<shared::session::Session>>` +
    `let session = require_session(session)?;`，并向 helper 传 `&session`。
- `oa4rust/backend/crates/attendance_assemble_control/src/tests_u2_legacy.rs`：
  `u2l_dingding_core_routes_reachable`、`u2l_qywx_routes_reachable` 中
  `GET /dingding|qywx/sync/list`、`PUT /dingding|qywx/attendance/list/x/next/20`
  四条期望从 `INTERNAL_SERVER_ERROR` 改 `UNAUTHORIZED`（无会话先过门，mock_pool 下 401）。
- `oa4rust/backend/crates/attendance_assemble_control/tests/t595_attendance_ddqy_gate_contract.rs`
  （新增，368 行）：两个真库契约用例
  `ddqy_detail_list_requires_session_and_owner_scope` 与
  `ddqy_sync_list_admin_only`；t595- 夹具 + canary（location_result / exception_message）。

## 验证（隔离真库）

隔离 postgres + Rust 容器，迁移全量应用，`DB_REQUIRED=1`：

- RED（HEAD 版 `lib.rs` + 新契约）：`cargo test -p attendance_assemble_control
  --test t595_attendance_ddqy_gate_contract -- --test-threads=1`
  → 0 passed; 2 failed; 0 ignored；匿名
  `PUT .../dingding/attendance/list/t595-/next/20` 返回 200 且 data 含
  `t595-dd-canary-a`/`t595-dd-canary-b`（left:200 right:401）；匿名
  `GET .../dingding/sync/list` 返回 200 且含 `t595-sync-canary-dd`。EXIT=101。
- GREEN（补丁版）：同命令 2 passed; 0 failed; 0 ignored; 0.20s；EXIT=0。
- `cargo test -p attendance_assemble_control --lib -- --test-threads=1`：
  249 passed; 0 failed; 15 ignored; 1.42s; EXIT=0。
- `cargo test -p attendance_assemble_control --test t563_attendance_gate_contract -- --test-threads=1`：2 passed; 0 failed。
- `cargo check --tests`：EXIT=0，Finished dev profile 1m 28s。
- `rustfmt --edition 2024 --check` 三个改动文件：0 差异（exit 0）。
- 说明：契约测试首次跑 1 passed / 1 failed 是测试 `call()` 未带
  `Content-Type: application/json`（axum `Option<Json<Value>>` 抽成 None，body.user
  不生效）→ 给 call() 加 `.header("content-type", "application/json")` 后 2 passed；
  产品代码未变。

## 结果

t593-N1 已收口：四条 dingding/qywx 明细/同步记录读口全部先过 Session 门；
非 admin 打卡明细只见本人（点名他人 403），admin 可全量；sync list 按同族
管理员档（匿名 401、非 admin 403、admin 200）。真库 RED→GREEN 可区分，
`attendance_assemble_control` 全量 lib 249/0/15 与既有 t563 契约 2 passed 不回归，
`cargo check --tests` 通过。

## 遗留风险

- `AttendanceApp.vue:883-898` 的 `loadAttOrg` 未按 admin 隐藏/兜底，
  非 admin 点击「按单位/同步」会因 sync/list 403 让 Promise.all 失败并 toast 加载失败；
  前端不在本任务 inScope，建议后续按角色隐藏或容忍 403。
- `x_attendance_sync_record` 无归属列，sync list 取管理员档属 fail-closed 的推断口径，
  若后续产品要求普通用户可见同步状态，需另加可归属的设计。
- 未改已收口的 t563 端点。
