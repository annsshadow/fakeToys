# t665 message ws 在线人员枚举三端点补 Session 门（t659-C3）

## 元数据
- 任务：t665（attempt 2）
- 归属子项目：oa4rust
- 日期：2026-12-24
- 风险级别：P1（匿名可枚举在线人员身份）
- 关联任务：t659（只读巡检）
- 提交分组：仅 `message_assemble_communicate` crate 与本台账

## 依据
t659 只读巡检 C3 确认 `oa4rust/backend/crates/message_assemble_communicate/src/routes.rs:38-40` 的三条 GET 路由（`/ws/count/person`、`/ws/list/person/current/node`、`/ws/list/person`）映射到 `src/lib.rs` 的 `ws_count_person`、`ws_list_person_current_node`、`ws_list_person`，均只注入 `Pool`、无 Session 提取器，直接 `SELECT ... FROM x_message_ws_session WHERE disconnected_at IS NULL`，匿名即可读取去重人数与在线人员（含节点分组）。同 crate `send_message` 等写口已使用 `require_session(Option<Extension<Session>>)`（`lib.rs:110-114`），本组读口口径一致但未接入。前端无生产调用方，收敛到登录态不影响现网功能。

## 改动
- `oa4rust/backend/crates/message_assemble_communicate/src/lib.rs`：三个 handler 统一新增 `session: Option<Extension<shared::session::Session>>` 参数，进入任何 SQL 前调用 `require_session(session)?`（匿名 401）。
- `oa4rust/backend/crates/message_assemble_communicate/src/tests_u2.rs`：`u2_ws_family_reachable` 中三条匿名断言由 `SERVICE_UNAVAILABLE` 同步为 `UNAUTHORIZED`；`u2_ws_count_person_fails_internal_without_db` 直调补 `Some(Extension(test_session()))`，保持 mock_pool 下 `Unavailable` 断言。
- `oa4rust/backend/crates/message_assemble_communicate/tests/t665_ws_online_person_session_gate_contract.rs`：新增真库契约，种子 `x_message_ws_session`（person canary、未断开），覆盖三条路由的匿名与已登录会话两臂。

## 验证
- RED（修复前）：真库契约逐条裸跑，输出 `T665_ANON .../count/person status=200`、`.../list/person/current/node status=200 leaked=true`、`.../list/person status=200 leaked=true`，首条断言 `匿名须 401` 失败。
- GREEN（修复后）：三条路由 `T665_ANON status=401 leaked=false`，已登录会话 `200` 且 list 两臂 `has_canary=true`；契约 1 passed / 0 failed。
- 变异可区分：临时移除三处新增 `require_session` 调用，契约重新出现匿名 200 且 list 两臂 `leaked=true`；恢复后复测 1 passed / 0 failed。
- `cargo test -p message_assemble_communicate --lib -- --test-threads=1`：97 passed / 0 failed / 0 ignored。
- `cargo check --tests -p message_assemble_communicate`：通过。
- `rustfmt --edition 2024 --check src/lib.rs src/tests_u2.rs tests/t665_ws_online_person_session_gate_contract.rs`：0 差异。

## 结果
三条在线人员读口已收敛到登录态：匿名 401 且响应不含人员数据，已登录会话可见在线人数与人员列表；无既有测试回归，路由注册与动词保持不变。

## 遗留风险
- 在线人员列表对任意登录用户可见属既有业务口径（设置里展示在线同事），本轮只收口匿名；如后续需要按组织范围收窄，应在 handler 层追加单位/角色过滤并单独验收。
- 统一断言为 401 后，若后续为该组路由再加 admin 门，需同步把测试改为 403 并补充 admin 放行臂。
