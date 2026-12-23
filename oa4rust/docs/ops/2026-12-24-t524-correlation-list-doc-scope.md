# t524 correlation_list_* 会话、文档读门与 docId 过滤

- 任务：t524（来源 t517-3），attempt 1 `c65ea9eb-bc5a-4068-b63c-caf8711ca593`
- 范围：仅 oa4rust/；未改其它子项目。

## 背景与根因

`oa4rust/backend/crates/cms_assemble_control/src/lib.rs` 的
`correlation_list_doc_docId` 与 `correlation_list_doc_docId_site_site`
（路由 `routes.rs:471-472`）没有 Session 参数，也不读取 path 里的 `docId`/`site`，
直接 `list_from_table_filtered_legacy(&pool, "x_cms_correlation", "deleted_at IS NULL", &[])`，
即整表导出文档关联关系 `x_cms_correlation`（`migrations/023_create_cms_assemble_tables.sql:48-55`：
`doc_id`、`related_doc_id`、`correlation_type`）。`/cms` 只要求 Authenticated
（`shared_http/src/middleware/rbac.rs:287`），任意登录用户都能看到所有文档的关联图。

## 修复

- 两个 handler 增加 `Option<Extension<shared::session::Session>>`，先 `require_session`（匿名 401）。
- 按 path 的 `docId` 调 `cms_gate_document_read(&pool, Some(&actor), &doc_id)`：
  `NotFound` → 错误信封 `document not found`，`Forbidden` → 403，`Allowed` → 继续。
  这样草稿只有创建人/管理员可读，已发布文档按其读规则放行。
- 查询改为 `deleted_at IS NULL AND doc_id = $1`，只返回该文档的关联行。
- `_site_site` 的路由有两个 path 参数，改为 `Path<(String, String)>`，`site` 暂不参与过滤
  （与旧语义一致，仅保留路径兼容）。

## 验证

- 新增真库守卫
  `cms_assemble_control/src/security_gate_tests_read_a_b1.rs::b1_cms_correlation_list_requires_session_doc_gate_and_doc_scope`：
  A 建 draft/published 文档各 1 条关联；对 `/correlation/list/doc/{draft}` 与
  `.../site/any` 断言匿名 401、B 403/404 且不含草稿关联 id、A 与 ADMIN 200 且只含草稿
  关联 id（不含另一文档的关联 id）；B 读已发布文档 200 且只含已发布关联 id。
- RED（旧 handler，快照内未加门版本）：
  `cargo test -p cms_assemble_control --lib b1_cms_correlation_list_requires_session_doc_gate_and_doc_scope -- --nocapture --test-threads=1`
  → FAILED：匿名 GET 返回 200，响应同时含 draft 与 published 两条关联行，断言 401 失败。
- GREEN（修复后）：同命令 → `1 passed; 0 failed`。
- 全量：`cargo test -p cms_assemble_control --lib -- --test-threads=1`
  → `451 passed; 1 failed; 4 ignored`。唯一失败为
  `security_gate_tests::log_family_admin_gate_tests::log_family_frontend_and_backend_routes_are_bidirectionally_covered`，
  原因是隔离快照缺 `frontend/apps/desktop/src` 目录（环境限制，非本改动回归）。
- 格式：`rustfmt --edition 2024 --check` 对 `lib.rs` 与守卫文件均为 0 差异。

## 结果与验收

- 验收：两个 correlation 列表读口匿名 401；非授权用户对草稿 403/404 且不含关联行；创建人与 ADMIN 读草稿 200 且只含该文档关联；已发布文档按读规则对他人放行。真库守卫 GREEN `1 passed`。
- 全量单测 `451 passed; 1 failed; 4 ignored`，唯一失败为隔离快照缺前端源码导致的环境性失败（见「验证」），非本改动回归。
- 结论：t517-3 范围内的问题已修复。

## 风险与遗留

- 前端只在 `frontend/packages/apis/src/index.ts` 定义了 correlation 客户端，
  `frontend/apps`（desktop/mobile）无实际调用；改动不影响现有页面。
- `correlation_doc_docId_delete`（`lib.rs:2300-2347`）与
  `correlation_update_doc_docId`（`:2367-2410`）仍无门，但当前未被路由注册，
  属 t517 已记录的衍生问题，不在本任务范围。
