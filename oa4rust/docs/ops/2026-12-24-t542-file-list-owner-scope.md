# t542 /file/list 别名补会话与属主过滤

- 任务：t542（来源 t537 高危），attempt 2 `cacf92a3-a29d-438f-a479-24335986616c`
- 范围：仅 oa4rust/；未改其它子项目。

## 背景与根因

`oa4rust/backend/crates/cms_assemble_control/src/lib.rs` 的
`file_list_appInfo_appInfoFlag`、`file_list_id_next_count`、`file_list_id_prev_count`
（路由 `routes.rs:473`、`:682`、`:683`）没有 Session 参数，直接
`list_from_table_filtered_legacy(&pool, "x_cms_file", "deleted_at IS NULL", &[])`，
忽略 path 的 `appInfoFlag` / `id` / `count`，整表导出 `x_cms_file`
（`migrations/023_create_cms_assemble_tables.sql:57` 起，含 `content_base64`）。
`/file` 只要求 Authenticated（`shared_http/src/middleware/rbac.rs:289`），
任意登录用户即可读到所有人的文件正文。

## 修复

- 抽出 `file_metadata_list(&Pool, &Session)`：先查管理员身份，再
  `SELECT id, app_id, name, size, content_type, creator, create_time::text FROM x_cms_file
   WHERE deleted_at IS NULL AND (creator = $1 OR $2) ORDER BY create_time DESC`
  ——显式投影，不含 `content_base64`；非管理员只看本人文件。
- 三个 handler 增加 `Option<Extension<shared::session::Session>>`，先 `require_session`
  （匿名 401），再调用上述 helper。
- `file_flag` 改为复用同一 helper，行为不变（t522 的会话 + 属主/管理员 + 去正文口径）。
- path 参数仍不参与过滤（与旧实现一致）；按 id 收窄列表属语义对齐，未在本任务展开。

## 验证

- 新增真库守卫
  `cms_assemble_control/src/security_gate_tests_read_a_b1.rs::b1_cms_file_list_variants_require_session_and_owner_scope`：
  A 插入带 canary 的 `x_cms_file`；对 `/file/list/appInfo/any`、
  `/file/list/{id}/next/10`、`/file/list/{id}/prev/10` 断言匿名 401、B 只允许 200（无 A 行）
  或 403、A 与 ADMIN 200 且含文件行但不含 canary。
- RED（旧 handler）：
  `cargo test -p cms_assemble_control --lib b1_cms_file_list_variants_require_session_and_owner_scope -- --nocapture --test-threads=1`
  → FAILED：匿名 GET 返回 200，响应含 3 行文件数据（含 `content_base64` canary），断言 401 失败。
- GREEN（修复后）：同命令 → `1 passed; 0 failed`。
- 全量：`cargo test -p cms_assemble_control --lib -- --test-threads=1`
  → `452 passed; 1 failed; 4 ignored`。唯一失败为
  `security_gate_tests::log_family_admin_gate_tests::log_family_frontend_and_backend_routes_are_bidirectionally_covered`，
  原因是隔离快照缺 `frontend/apps/desktop/src` 目录（环境限制，非本改动回归）。
- 格式：`rustfmt --edition 2024 --check` 对 `lib.rs` 与守卫文件均为 0 差异。

## 结果与验收

- 验收：三条 `/file/list` 路由匿名 401；普通用户 B 读不到 A 的文件行与正文；
  创建人 A 与 ADMIN 可见元数据且不含 `content_base64`。真库守卫 GREEN `1 passed`。
- 结论：t537 高危项已修复。

## 风险与遗留

- `file_flag_appInfo_appInfoFlag`（`lib.rs:3761-3765`）仍是同款整表导出，但未被
  `routes.rs` 注册；如后续挂路由需一并收口。
- t537 中危项 `/cms/assemble/control/view/list` 全表导出不在本任务范围。
