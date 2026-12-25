# t522 GET /file/flag 归属范围与正文脱敏

- 任务：t522（来源 t517-1），attempt 3 `ac40eed8-3351-422c-a3ec-2f5b36b67c23`
- 范围：仅 oa4rust/；未改其它子项目。

## 背景与根因

`oa4rust/backend/crates/cms_assemble_control/src/lib.rs:3690 file_flag` 原先没有 Session 参数，也没有归属门，直接调用
`list_from_table_filtered_legacy(&pool, "x_cms_file", "deleted_at IS NULL", &[])`，等价于 `SELECT * FROM x_cms_file`。
`/file` 在 `shared_http/src/middleware/rbac.rs:289` 只要求 Authenticated，因此任意登录用户都能拿到全表，
其中 `content_base64`（`migrations/023_create_cms_assemble_tables.sql:63`）是文件正文。

## 修复

- `file_flag` 增加 `Option<Extension<shared::session::Session>>`，先 `require_session`（无会话 401）。
- 改为显式投影：`id, app_id, name, size, content_type, creator, create_time::text`，不再返回 `content_base64`。
- 过滤条件：`deleted_at IS NULL AND (creator = $1 OR $2)`；`$2` 来自 `shared::middleware::is_admin`，
  即只有文件创建人本人或管理员能看到该行元数据。
- 正文仍走已有门控的 `file_id_content` / `file_id_download`（`cms_gate_owned_read`）。

## 验证

- 新增真库守卫 `cms_assemble_control/src/security_gate_tests_read_a_b1.rs::b1_cms_file_flag_requires_session_and_owner_scope`：
  A 建 canary 文件；匿名 401；B 只能 200（过滤后为空）或 403，且响应不含 canary 与 A 的 file id；
  A 与 ADMIN 200、含 file id、不含 canary。
- RED（旧 handler，快照内临时还原）：`cargo test -p cms_assemble_control --lib b1_cms_file_flag_requires_session_and_owner_scope -- --nocapture --test-threads=1`
  → FAILED：`匿名 /file/flag 必须 401`，`left: 200`，`right: 401`。
- GREEN（修复后）：同命令 → `1 passed; 0 failed`。
- 全量：`cargo test -p cms_assemble_control --lib -- --test-threads=1`
  → `449 passed; 1 failed; 4 ignored`。唯一失败为
  `security_gate_tests::log_family_admin_gate_tests::log_family_frontend_and_backend_routes_are_bidirectionally_covered`，
  原因是隔离快照缺 `frontend/apps/desktop/src` 目录（环境限制，非本改动回归）。
- 格式：`rustfmt --edition 2024 --check` 对 `lib.rs` 与守卫文件均为 0 差异。

## 结果与验收

- 验收：`/file/flag` 匿名 401；非创建人非管理员只能得到过滤后的 200（空集）或 403，且响应不含他人文件正文 / file id；创建人与 ADMIN 可见文件元数据（不含正文）。真库守卫 GREEN `1 passed`。
- 全量单测 `449 passed; 1 failed; 4 ignored`，唯一失败为隔离快照缺前端源码导致的环境性失败（见「验证」），非本改动回归。
- 结论：t517-1 范围内的问题已修复；t517-2 / t517-3 留给后续任务。

## 风险与遗留

- `oa4rust/frontend` 与 `oa4rust/mobile` 目前均未调用 `/file/flag`（0 命中），改动不影响现有页面。
- 管理员仍可看到全表元数据（不含正文），如需更严可改为按 app/业务再收窄。
- 本次只修 t517-1；t517-2（script_list_* 导出 script_content）与 t517-3（correlation_list 全表）不在本任务范围。
