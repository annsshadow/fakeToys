# t543 /cms/assemble/control/{view,xform}/list 管理员门

- 任务：t543（来源 t537 中危），attempt 1 `04ad48f7-54f8-4104-abec-d9e6fb1e33f3`
- 范围：仅 oa4rust/；未改其它子项目。

## 背景与根因

`oa4rust/backend/crates/cms_assemble_control/src/lib.rs` 的 `cms_control_view_list`
（`routes.rs:269`）与 `cms_control_xform_list`（`routes.rs:270`）没有 Session 参数，
直接 `list_from_table_filtered_legacy` 整表导出 `x_cms_view`（含 `view_config`）
与 `x_cms_form`（含 `definition`）。`/cms` 只要求 Authenticated
（`shared_http/src/middleware/rbac.rs:287`），任意登录用户即可读到全部设计器配置。
同族 CRUD 写面（`dict_create`/`form_create`/`view_*` 等，`lib.rs:966` 起）全部
`u2_require_admin`，读面比写面更宽，属权限不一致。

## 修复

- `cms_control_view_list`（`lib.rs:890-900`）与 `cms_control_xform_list`
  （`lib.rs:902-912`）增加 `Option<Extension<shared::session::Session>>`：
  先 `require_session`（匿名 401），再 `u2_require_admin`（非管理员 403），
  然后才执行原查询。
- 未改 `cms_control_dict_list`（`:874-878`）与 `cms_control_form_list`（`:882-886`）：
  form 族已登记 IDOR-P2-22；dict 见「风险与遗留」。

## 验证

- 新增真库守卫
  `cms_assemble_control/src/security_gate_tests_read_a_b1.rs::b1_cms_control_view_and_xform_list_require_admin`：
  A 插入带 canary 的 `x_cms_view` 与 `x_cms_form`；对 `/cms/assemble/control/view/list`
  与 `/cms/assemble/control/xform/list` 断言匿名 401、普通用户 B 403 且不含 canary/行 id、
  ADMIN 200 且含行 id。
- RED（旧 handler）：
  `cargo test -p cms_assemble_control --lib b1_cms_control_view_and_xform_list_require_admin -- --nocapture --test-threads=1`
  → FAILED：匿名 GET `/cms/assemble/control/view/list` 返回 200，data 含
  `view_config: "r6a1-t543-view-config-canary"`，断言 401 失败。
- GREEN（修复后）：同命令 → `1 passed; 0 failed`。
- 全量：`cargo test -p cms_assemble_control --lib -- --test-threads=1`
  → `453 passed; 1 failed; 4 ignored`。唯一失败为
  `security_gate_tests::log_family_admin_gate_tests::log_family_frontend_and_backend_routes_are_bidirectionally_covered`，
  原因是隔离快照缺 `frontend/apps/desktop/src`（环境限制，非本改动回归）。
- 格式：`rustfmt --edition 2024 --check` 对 `lib.rs` 与守卫文件均为 0 差异。

## 结果与验收

- 验收：view/list 与 xform/list 匿名 401、普通用户 403、管理员 200；view_config 与
  form definition 不再对普通用户导出。真库守卫 GREEN `1 passed`。
- 结论：t537 中危项已修复。

## 风险与遗留

- `cms_control_dict_list`（`lib.rs:874-878`，`routes.rs:267`）同样无会话导出
  `x_cms_surface_appdict`；`cms_control_form_list`（`:882-886`，`routes.rs:268`）
  导出 `x_cms_form`。两者未在本任务改动：form 已登记 IDOR-P2-22，dict 建议登记。
- 前端未发现 `/cms/assemble/control/{view,xform}/list` 的调用方，收紧不影响现有页面。
