# t523 script_list_* 全表导出收口到管理员

- 任务：t523（来源 t517-2），attempt 1 `b5b0dbbf-abf5-4437-b43d-e71ce70b1199`
- 范围：仅 oa4rust/；未改其它子项目。

## 背景与根因

`oa4rust/backend/crates/cms_assemble_control/src/lib.rs` 的七个 `script_list_*` /
`script_flag_appInfo_appInfoFlag` handler 没有 Session 参数，也没有门，直接
`list_from_table_filtered_legacy(&pool, "x_cms_script", "deleted_at IS NULL", &[])`，
即整表导出 `x_cms_script`。该表含 `script_content TEXT` 与 `creator`
（`oa4rust/backend/migrations/023_create_cms_assemble_tables.sql:137-147`）。
`/cms` 在 `shared_http/src/middleware/rbac.rs:287` 只要求 Authenticated，
因此任意登录用户都能读到所有脚本源码。

## 修复

- 七个 handler 统一增加 `Option<Extension<shared::session::Session>>`：
  `script_list_app_appId_name_name`、`script_list_app_flag`、`script_list_manager`、
  `script_list_paging_page_size_size`、`script_list_id_next_count`、
  `script_list_id_prev_count`、`script_flag_appInfo_appInfoFlag`。
- 先 `require_session`（无会话 401），再 `u2_require_admin(&pool, &session)`
  （非管理员 403）。`u2_require_admin` 见 `lib.rs:8355-8361`，内部
  `shared::middleware::is_admin`。
- 选择管理员门而非最小投影：这些列表返回整表（含 `script_content`），且
  `oa4rust/frontend` 与 `oa4rust/mobile` 均无 `/script/list/` 调用（0 命中），
  没有非管理员读取方；单脚本读 `script_id` 已是 creator/管理员门控
  （`lib.rs:6097-6108`）。其中 `script_list_manager` 与
  `script_flag_appInfo_appInfoFlag` 当前未被 `routes.rs` 注册，也一并补齐。

## 验证

- 新增真库守卫
  `cms_assemble_control/src/security_gate_tests_read_a_b1.rs::b1_cms_script_list_requires_admin_and_hides_script_content`：
  A 建 canary 脚本；对 5 条已注册路由（GET app/name、GET app/flag、
  POST paging、GET next、GET prev）断言匿名 401、A/B 只能 200/403 且响应不含
  canary 或脚本 id、ADMIN 200。
- RED（旧 handler）：`cargo test -p cms_assemble_control --lib b1_cms_script_list_requires_admin_and_hides_script_content -- --nocapture --test-threads=1`
  → FAILED：匿名 GET 返回 200，响应含 `t238-script` 与
  `r6a1-t523-source-canary`，断言 401 失败（`left: 200`，`right: 401`）。
- GREEN（修复后）：同命令 → `1 passed; 0 failed`。
- 全量：`cargo test -p cms_assemble_control --lib -- --test-threads=1`
  → `450 passed; 1 failed; 4 ignored`。唯一失败为
  `security_gate_tests::log_family_admin_gate_tests::log_family_frontend_and_backend_routes_are_bidirectionally_covered`，
  原因是隔离快照缺 `frontend/apps/desktop/src` 目录（环境限制，非本改动回归）。
- 格式：`rustfmt --edition 2024 --check` 对 `lib.rs` 与守卫文件均为 0 差异。

## 结果与验收

- 验收：七个 `script_list_*` / `script_flag_appInfo_appInfoFlag` handler 均先要求会话（匿名 401），再要求管理员（非管理员 403）；普通用户响应不含脚本内容或脚本 id，ADMIN 200。真库守卫 GREEN `1 passed`。
- 全量单测 `450 passed; 1 failed; 4 ignored`，唯一失败为隔离快照缺前端源码导致的环境性失败（见「验证」），非本改动回归。
- 结论：t517-2 范围内的问题已修复；t517-3（correlation_list）留给后续任务。

## 风险与遗留

- 管理员仍可看到全部脚本源码（符合管理用途）；普通用户如需脚本能力，应走
  `script_id` 的 creator 门控或另做最小投影。
- 本次只修 t517-2；t517-3（correlation_list 全表）不在本任务范围。
