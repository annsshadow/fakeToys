# t481 anonymous fileinfo 下载镜像读口补 Session + 文档读门

- 任务：t481（attempt `1c7c7460-3da9-494b-87a1-f458492f73ce`），承接 t461 M4 / t475 复核。
- 范围：`oa4rust/backend/crates/cms_assemble_control/src/lib.rs`、`security_gate_tests_read_a_b1.rs`、本台账。

## 背景

t461 已把 `routes.rs:372`、`:762`、`:763` 从 `get` 改为 `get_service`，否则 axum 无法为这些 handler 注入 `Option<Extension<Session>>`。t475 复核发现：三条路由背后的 handler 仍然既不取 Session，也没有文档读门控，直接按 `doc_id` / `file_id` 返回 `x_cms_fileinfo` 的 `original_name`、`size`、`content_type` 等元数据。

## 根因

- `lib.rs:4081-4105 anonymous_fileinfo_download_document_id(pool, Path(doc_id))`
- `lib.rs:4109-4133 anonymous_fileinfo_download_document_id_stream(pool, Path(doc_id))`
- `lib.rs:4889-4909 fileinfo_id_document_documentId(pool, Path((file_id, doc_id)))`

三者都没有 `session` 参数。同文件中已门控的 `fileinfo_download_document_id`（`:4209-4240`）与 `_stream`（`:4244-4254`）早已使用 `require_session` + `cms_gate_document_read`，说明这是遗漏而非设计。

## 修复

对三个 handler 增加：

```rust
session: Option<Extension<shared::session::Session>>,
```

并在查询前执行：

```rust
let session = require_session(session)?;
match cms_gate_document_read(&pool, Some(&session), &doc_id).await? {
    U2Gate::NotFound => return Err(AppError::NotFound),
    U2Gate::Forbidden => return Err(AppError::Forbidden),
    U2Gate::Allowed => {}
}
```

`cms_gate_document_read` 位于 `lib.rs:8404-8417`，公共骨架 `cms_read_gate` 位于 `:8373-8402`；语义与已门控的下载口一致：未命中 allowed 时，用 exists 查询区分 404 与 403。

## 验证

新增真库守卫 `security_gate_tests_read_a_b1.rs` 末尾
`b1_cms_anonymous_fileinfo_download_mirrors_require_session_and_doc_gate`：

- 建 A 的 draft / published 文档各一条，各挂一条 `x_cms_fileinfo`（canary `r6a1-t481-draft-canary` / `r6a1-t481-pub-canary`，`file_id` 使用独立值）。
- 对 4 条镜像 URL 断言：匿名 401 且不含 canary；B 403/404 且不含 canary；A 与 ADMIN 200 且含 canary。
- 已发布文档：B 登录后 200 且含 published canary。

命令与结果：

- RED（旧 handler + 新守卫）：`cargo test -p cms_assemble_control --lib b1_cms_anonymous_fileinfo_download_mirrors_require_session_and_doc_gate -- --nocapture --test-threads=1` → `:1229 匿名 /anonymous/fileinfo/download/document/... 必须 401`，实际 200。
- GREEN（修复后）：同一命令 → `1 passed; 0 failed`。
- 全量：`cargo test -p cms_assemble_control --lib -- --test-threads=1` → 448 passed / 1 failed / 4 ignored；唯一失败是 `log_family_frontend_and_backend_routes_are_bidirectionally_covered`，原因是隔离快照没有前端目录（`/work/oa4rust/frontend/apps/desktop/src`），与本改动无关。
- `rustfmt --edition 2024 --check` 两个文件 0 差异。

真库环境复用 `t475-pg`（PG16，454 表）与容器 `t481-rust`（`rust:1.100-bookworm`，最小快照 `D:/tmp/t481-verify`，`DATABASE_URL` 指向 `t475-pg`）。

## 风险与遗留

- `security_gate_tests_read_a_b1.rs:6` 注释「published 全员（含匿名）可读」已与新门控口径不一致：匿名现在一律 401，published 文档对任意已登录用户可读。建议后续单独修注释。
- `fileinfo_id_document_documentId` 的 `file_id` 是 `x_cms_fileinfo.file_id` 列，不是主键 `id`；调用方需按真实列传参。
- 未改动 `routes.rs`（t461 已完成）与其它 anonymous 读口。
