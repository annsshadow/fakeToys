# 跨列身份 OR 收敛与 AdminCache 清理（t188）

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

## 遗留风险

- `Session` 仍保存 `unique_id`（t132 立项，未动）。
- `crates/control/src/person.rs:53` 的管理端 flag 查询仍是
  `id = $N OR unique_id = $N OR name = $N`：它不是会话身份，但同一 flag 命中多人时
  可能操作错行，建议后续统一。
- 登录/认证类单列 `unique_id = $N` 查询语义正确，未改。
- `AdminCache` 已无引用，删除不影响行为；若未来要缓存，必须以解析后的 id 为键。
