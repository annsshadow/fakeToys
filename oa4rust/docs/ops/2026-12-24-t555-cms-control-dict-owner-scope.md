# t555 /cms/assemble/control/dict/list 会话与属主过滤

- 任务：t555（来源 t543 遗留），attempt 2 `ee7b244a-6763-4f26-bc76-13fc4b299863`
- 范围：仅 oa4rust/；未改其它子项目。

## 背景与根因

`oa4rust/backend/crates/cms_assemble_control/src/lib.rs` 的 `cms_control_dict_list`
（`routes.rs:267`）没有 Session 参数，直接
`list_from_table_filtered_legacy(&pool, "x_cms_surface_appdict", "deleted_at IS NULL", &[])`，
整表导出应用数据字典（`migrations/023_create_cms_assemble_tables.sql:160-169`：
`app_info_flag`、`app_dict_flag`、`path_levels`、`data_value`、`creator`）。
`/cms` 只要求 Authenticated（`shared_http/src/middleware/rbac.rs:287`），
任意登录用户即可读到全部字典配置；而同族写面 `dict_create`/`dict_save`/`dict_delete`
均 `u2_require_admin`，读宽于写。

## 修复

- `cms_control_dict_list`（`lib.rs:874-900`）增加
  `Option<Extension<shared::session::Session>>`：先 `require_session`（匿名 401）。
- 查询改为显式投影并过滤：
  `SELECT id, app_info_flag, app_dict_flag, path_levels, data_value, creator, create_time::text
   FROM x_cms_surface_appdict
   WHERE deleted_at IS NULL AND (creator = $1 OR $2) ORDER BY create_time DESC`，
  `$2` 为管理员标志；普通用户只看本人创建的字典，管理员看全部。
- 未动 `cms_control_form_list`（`lib.rs:902-908`，已登记 IDOR-P2-22）。

## 验证

- 新增真库守卫
  `cms_assemble_control/src/security_gate_tests_read_a_b1.rs::b1_cms_control_dict_list_requires_session_and_owner_scope`：
  A 插入带 canary 的 `x_cms_surface_appdict`；断言匿名 401、B 200 但不含 canary/行 id、
  A 与 ADMIN 200 且含行 id。
- RED（旧 handler）：
  `cargo test -p cms_assemble_control --lib b1_cms_control_dict_list_requires_session_and_owner_scope -- --nocapture --test-threads=1`
  → FAILED：匿名 GET 返回 200，data 含 `data_value: "r6a1-t555-dict-value-canary"`，断言 401 失败。
- GREEN（修复后）：同命令 → `1 passed; 0 failed`。
- 全量：`cargo test -p cms_assemble_control --lib -- --test-threads=1`
  → `454 passed; 1 failed; 4 ignored`。唯一失败为
  `security_gate_tests::log_family_admin_gate_tests::log_family_frontend_and_backend_routes_are_bidirectionally_covered`，
  原因是隔离快照缺 `frontend/apps/desktop/src`（环境限制，非本改动回归）。
- 格式：`rustfmt --edition 2024 --check` 对 `lib.rs` 与守卫文件均为 0 差异。

## 结果与验收

- 验收：dict/list 匿名 401；普通用户只看到本人字典（B 为空列表）；创建人与管理员可见。
  真库守卫 GREEN `1 passed`。
- 结论：t543 遗留的 dict/list 无会话导出已修复。

## 风险与遗留

- `cms_control_form_list`（`lib.rs:902-908`）仍整表导出 `x_cms_form`，属已登记
  IDOR-P2-22，不在本任务范围。
- 本改动按 creator/admin 过滤；若后续有跨用户共享字典的读需求，需要另行设计共享语义。
