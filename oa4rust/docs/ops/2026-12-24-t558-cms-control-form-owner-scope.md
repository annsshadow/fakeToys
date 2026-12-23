# t558 /cms/assemble/control/form/list 会话与属主过滤（IDOR-P2-22）

- 任务：t558（来源 t555 遗留；任务 subject 误写为 t560），attempt 2 `fd2d09f8-3370-4a76-96b4-b5891f3291dd`
- 范围：仅 oa4rust/；未改其它子项目。

## 背景与根因

`oa4rust/backend/crates/cms_assemble_control/src/lib.rs` 的 `cms_control_form_list`
（`routes.rs:268`）没有 Session 参数，直接
`list_from_table_filtered_legacy(&pool, "x_cms_form", "deleted_at IS NULL", &[])`，
整表导出表单定义（`migrations/023_create_cms_assemble_tables.sql:81-90`：
`definition`、`status`、`creator` 等）。`/cms` 只要求 Authenticated
（`shared_http/src/middleware/rbac.rs:287`），任意登录用户即可读到所有表单的
完整定义；同族写面 `form_create`/`form_save`/`form_delete` 均 `u2_require_admin`。
该缺口已登记为 IDOR-P2-22。

## 修复

- `cms_control_form_list`（`lib.rs:902-928`）增加
  `Option<Extension<shared::session::Session>>`：先 `require_session`（匿名 401）。
- 查询改为显式投影并过滤：
  `SELECT id, app_id, name, definition, status, creator, create_time::text
   FROM x_cms_form
   WHERE deleted_at IS NULL AND (creator = $1 OR $2) ORDER BY create_time DESC`，
  `$2` 为管理员标志；普通用户只看本人创建的表单，管理员看全部。
- 至此 `cms_control_{dict,form,view,xform}_list` 四个同族读口均有会话与属主/管理员过滤。

## 验证

- 新增真库守卫
  `cms_assemble_control/src/security_gate_tests_read_a_b1.rs::b1_cms_control_form_list_requires_session_and_owner_scope`：
  A 插入带 canary definition 的 `x_cms_form`；断言匿名 401、B 200 但不含 canary/行 id、
  A 与 ADMIN 200 且含行 id。
- RED（旧 handler）：
  `cargo test -p cms_assemble_control --lib b1_cms_control_form_list_requires_session_and_owner_scope -- --nocapture --test-threads=1`
  → FAILED：匿名 GET 返回 200，data 含 seed 表单的完整 `definition` 与
  `r6a1-t558-definition-canary`，断言 401 失败。
- GREEN（修复后）：同命令 → `1 passed; 0 failed`。
- 全量：`cargo test -p cms_assemble_control --lib -- --test-threads=1`
  → `455 passed; 1 failed; 4 ignored`。唯一失败为
  `security_gate_tests::log_family_admin_gate_tests::log_family_frontend_and_backend_routes_are_bidirectionally_covered`，
  原因是隔离快照缺 `frontend/apps/desktop/src`（环境限制，非本改动回归）。
- 格式：`rustfmt --edition 2024 --check` 对 `lib.rs` 与守卫文件均为 0 差异。

## 结果与验收

- 验收：form/list 匿名 401；普通用户只看到本人表单（B 为空列表）；创建人与管理员可见。
  真库守卫 GREEN `1 passed`；IDOR-P2-22 的 `/cms/assemble/control/form/list` 读口已闭环。
- 结论：t555 报告的遗留项已修复。

## 风险与遗留

- 本改动按 creator/admin 过滤；若后续有跨用户共享表单的读需求，需要另行设计共享语义。
- 同族 `form/list/all`（`lib.rs` 内 `form_list_all`，`routes.rs:478`）仍是无会话全表导出，
  属同一登记族的不同别名，未在本任务范围；建议后续按同一 helper 收口。
