# 跨列身份 OR 收敛与 AdminCache 清理（t188）

- 元数据补录（t267）：任务 t188 ｜ attempt 未记录（正文只有「attempt 2」序号，无 id） ｜ 执行主体 未记录（原台账未署名） ｜ 日期 2026-12-23（:3） ｜ 父提交 未记录（多提交，见 :55 提交节） ｜ 判定 未记录（原台账未给 PASS/FAIL）

- 日期：2026-12-23
- 范围：`oa4rust/backend`（仅 oa4rust/）
- 来源：t178 遗留副本 + t185/t189 结论 + t188 任务卡

## 问题

会话里保存的是 `auth_person.unique_id`，但多处 SQL 用
`p.unique_id = $N OR p.id = $N` 猜测身份。`id` 与 `unique_id` 是两个独立唯一键，
一旦有人把 `unique_id` 设成另一个人的 `id`（注册只做同列查重），OR 就会把攻击者
解析成被撞者，导致越权。`shared_http` 的 `is_admin` 在 t131 已改为 unique 优先、
歧义拒绝；其余副本各自手写 OR，语义不一致。

## 改动

1. `crates/shared_db/src/identity.rs`
   - 新增 `caller_id_is(alias, ph)`：`<alias>.id = {resolve_expr(ph)}`，复用既有的
     「先按 unique_id、再按 id、两列命中不同行即拒绝」解析。
2. 24 处跨列 OR 副本统一改用 `shared::identity`：
   `attendance_assemble_control`、`attendance_core_entity`、`calendar_assemble_control`、
   `calendar_core_entity`、`component_assemble_control`、`correlation_service_processing`、
   `file_core_entity`、`hotpic_assemble_control`、`hotpic_core_entity`、`jpush`、
   `jpush_assemble_control`、`message_assemble_communicate`、`organization_assemble_authentication`、
   `organization_assemble_control`（含 `u2_helpers`）、`organization_assemble_personal`、
   `organization_core_entity`、`processplatform_service_processing`。
   各 crate 保留原守卫断言的大写符号名，改为同名的 `fn(actor_ph)`。
3. `crates/shared_http/src/middleware/rbac.rs`：删除死的 `AdminCache`
   （`is_admin` 已不读取，键为原始 session 字符串，误导且无收益）。
4. `crates/shared_http/src/session.rs`：`person_is_disabled` 先解析身份再查
   `auth_person.id`，取连接/查询错误与查无此人一律拒绝且不写缓存。
5. `crates/auth/src/bind.rs`：绑定会话前用 `canonical_bind_identity` 解析并校验
   （歧义/禁用/删除即拒绝）；未配置池的纯内存场景保持原串。
6. `crates/personal_extend/src/avatar.rs`：头像读取按解析后的目标行，且要求本人或
   管理员，替换原来的 `unique_id = $1 OR name = $1 OR id = $1`。
7. 新增守卫 `tests/r656c_identity_resolution_contract.rs`：扫描全部 `.rs`，禁止同一
   占位符同时出现在 `unique_id` 与 `id` 列；禁止 `AdminCache` 以原始 session 为键。

## 依据

- t131：`is_admin` 的 unique 优先、歧义 fail-closed 是正确参照。
- t175：`id`/`unique_id` 是独立唯一键，注册不查跨列。
- 不改 `Session` 存 `unique_id` 的架构（t132 已单独立项）。

## 验证

- RED：守卫首跑失败，报出跨列 OR 命中；修复后复跑 2 passed。
- 定向 crate 测试（21 个受影响 crate）：316 passed，1 failed
  `processplatform_service_processing` 的 `t140_3_reject_reactivates_latest_completed`
  （并发用例；单独复跑通过，判为既有 flake，与本次改动无关）。
- `r597a_calendar_idor_contract` 4/4、`r602_event_list_idor_contract` 3/3。
- `cargo fmt` 通过；受影响 crate 的 `cargo clippy` 通过。
  全仓 `--all-targets` 因 `utoipa-swagger-ui` 构建缓存缺文件（环境问题）未能完成。

## 提交

- `3705c9009` fix(oa4rust): 收敛跨列身份 OR 到统一解析并去除 AdminCache
- `3a7b7c7a0` test(oa4rust): 跨列身份 OR 全仓守卫与 AdminCache 守卫

## 结果（t267 补录）

原台账无独立结果节，按「验证」节归纳（未新增读数）：守卫 RED 后复跑 2 passed；21 个受影响 crate 316 passed / 1 failed；attempt 2：mcp_server 31 passed、r656d 1 passed、r656c 两项各 1 passed、bin 12 passed、shared_db identity 7 passed（无库静默 SKIP）、auth 116 passed / 4 ignored、personal_extend 25 passed / 1 ignored、shared_http 202 passed / 2 failed（环境相关，见 :93）。

## 遗留风险

- `Session` 仍保存 `unique_id`（t132 立项，未动）。
- `crates/control/src/person.rs:53` 的管理端 flag 查询仍是
  `id = $N OR unique_id = $N OR name = $N`：它不是会话身份，但同一 flag 命中多人时
  可能操作错行，建议后续统一。
- 登录/认证类单列 `unique_id = $N` 查询语义正确，未改。
- `AdminCache` 已无引用，删除不影响行为；若未来要缓存，必须以解析后的 id 为键。

## attempt 2（⑦ A2/B2 补齐）

- `crates/mcp_server/src/tool_bridge.rs` 末尾新增 `#[cfg(test)] mod a2_session_dispatch`：
  `mcp_tools_call_attaches_caller_session` 用自定义 `Router` + `RouteDef`，内部 handler 直接读
  `Request::extensions().get::<Session>()`。断言：`call_tool_with_session(..., Some(session))`
  让 handler 读到同一身份（`session:a2-user`）；`call_tool`（stdio/API-key）必须读到
  `no-session`，不得伪造。RED（修前）：不附 `Extension<Session>`，首条断言
  `内部请求必须携带调用者 Session，实际: HTTP 200:\nno-session` 失败。
- 新增 `tests/r656d_mcp_session_dispatch_contract.rs` 源级守卫
  `every_tool_dispatch_attaches_caller_session`：`src/main.rs` 有且仅有 1 处
  `call_tool_with_session(`（当前 :336）且三行窗口内含 `Some(session)`；
  `tool_bridge.rs` 的 `call_tool` 必须显式 `None`；`req_builder.extension(session)`
  必须在 `if let Some(session) = session` 分支内。反证：同一判定逻辑对
  「main 的 Some 改 None」「bridge 的 Some 分支改 is_some」两种变异文本均报 FAIL。
- 验证（`RUSTFLAGS='-C link-arg=-Wl,--exclude-all-symbols'`）：
  - `cargo test -p mcp_server --lib` → 31 passed / 0 failed（含新 A2）。
  - `cargo test -p oa4rust --test r656d_mcp_session_dispatch_contract` → 1 passed。
  - `cargo test -p oa4rust --test r656c_identity_resolution_contract identity_resolution_has_no_cross_column_or` → 1 passed。
  - `cargo test -p oa4rust --test r656c_identity_resolution_contract admin_cache_is_not_keyed_by_raw_session_string` → 1 passed。
  - `cargo test -p oa4rust --bin oa4rust` → 12 passed。
  - `cargo test -p shared_db --lib identity` → 7 passed（真库碰撞用例无库时静默 SKIP）。
  - `cargo test -p auth --lib` → 116 passed / 4 ignored；`cargo test -p personal_extend --lib` → 25 passed / 1 ignored。
  - `cargo fmt --check` 通过；`cargo clippy -p mcp_server --all-targets -- -D warnings` 与
    `cargo clippy -p oa4rust --test r656d_mcp_session_dispatch_contract -- -D warnings` 通过。
  - `cargo test -p shared_http --lib` → 202 passed / 2 failed：`t210_null_created_at_does_not_panic_validate_session`
    与 `t210_null_locked_does_not_panic_validate_session`，均为 `session.rs:631` 取 admin 连接
    `ConnectionRefused`（本机无 PostgreSQL），与 t204 记录的「纯缺 scratch DB」一致，非本次改动引入。
- 未完成/未验证（如实列出）：t189 卡中 ①③ 的命名 RED 用例
  （`bind_session_of_locked_person_must_be_rejected`、`login_session_role_gate_uses_person_id`、
  `require_owner_does_not_match_colliding_identifier`、`avatar_lookup_requires_identity_gate`）
  及 22 处逐 crate 的 `<crate>_gate_rejects_unique_id_collision` 尚未落地；它们都依赖 scratch DB
  才能有效运行，当前环境只能记 UNVERIFIED。身份解析的碰撞语义已由
  `shared_db::identity` 的纯逻辑用例与真库用例（有库时）覆盖。
