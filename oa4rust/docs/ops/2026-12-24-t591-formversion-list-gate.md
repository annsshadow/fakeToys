# t623 / t591-C1 `formversion_list_form_formId` 草稿整行导出收口

## 元数据

- 任务: t623（attempt 2 `fb3136e3-0dbe-419f-87c5-434bec4c9e57`）
- 日期: 2026-12-24
- 状态: PASS（真库 RED→GREEN + cms lib 全量 463/0/4 + check/tests + rustfmt 0 差异）
- 范围: 仅 `oa4rust/`（cms_assemble_control 3 个源文件与本台账）
- 提交: 已随 `5a659d843` 分组提交（仅本人 cms 文件），经 t628 独立验收 PASS
- 关联: t591 只读巡检 C1、t607（`form_runtime_by_document`/`form_runtime_by_id` 同口径）、t573 同族 form 导出收口

## 依据

t591 只读巡检指出 `oa4rust/backend/crates/cms_assemble_control/src/lib.rs:5705` `formversion_list_form_formId`（`routes.rs:719` `GET /formversion/list/form/{formId}`）无 Session 直接 `list_from_table_filtered_legacy(&pool, "x_cms_form_v2", "deleted_at IS NULL AND id = $1", &[&form_id])` → `SELECT *` 整行导出，匿名与任意登录用户均可读他人 draft 表单定义及内部列 `deleted_at`。同族参照 `lib.rs:5735` `formversion_id` 已使用 `cms_gate_published_read(&pool, "x_cms_form_v2", ...)` 并显式投影；但 `formversion_id` 未要求会话（published 匿名可读），故本次 C1 按验收口径叠加 `require_session` 使匿名统一 401。

## 改动

1. `lib.rs:5705-5730` `formversion_list_form_formId`：新增 `session: Option<Extension<shared::session::Session>>`，`let session = require_session(session)?;`（匿名 401）；`cms_gate_published_read(&pool, "x_cms_form_v2", &form_id, Some(&session))` 处理 `NotFound`（`ActionResult::error("form version not found")`）/ `Forbidden`（`AppError::Forbidden`）/ `Allowed`；以显式投影 `SELECT id, app_id, name, definition, status, creator, create_time FROM x_cms_form_v2 WHERE deleted_at IS NULL AND id = $1` 替代 `list_from_table_filtered_legacy` 的 `SELECT *`，保持 `ActionResult::legacy_success(Value::Array(data), count, 0)` 信封与列名兼容。
2. `security_gate_tests_read_a_b1.rs` 末尾新增 `b1_cms_formversion_list_form_requires_session_and_owner_scope`：真库建 A 的 draft 与 published `x_cms_form_v2` 版本各 1（canary `canary-r6a1-t623-draft` / `canary-r6a1-t623-pub`），断言 draft 匿名 401 且无 canary、B 403/404 且无 canary、A/ADMIN 200 且含 canary 与 version id 且不含内部列 `deleted_at`；published 匿名 401 且无 canary、B/A/ADMIN 200 且含 canary 且无 `deleted_at`；末尾清理 fixture。
3. `tests_generated.rs:3417` `test_formversion_list_form_formId`：原 route-presence 条件探针（404 时非空即通过）改为无条件断言 `StatusCode::UNAUTHORIZED`，守卫匿名 401 契约。

## 验证（隔离真库 `t586-pg` PG16 + Rust 容器 `t586-rust`）

- **RED（HEAD `lib.rs`，新守卫）**：`cargo test -p cms_assemble_control --lib b1_cms_formversion_list_form_requires_session_and_owner_scope -- --nocapture --test-threads=1` → `FAILED`，`security_gate_tests_read_a_b1.rs:2227:9: assertion left == right failed: 匿名 GET /formversion/list/form/r6a1-t623-draft-... 必须 401`，响应 `left: 200 / right: 401`，body 含 `definition` 中 `canary-r6a1-t623-draft` 与 `app_id`/`create_time`/`creator` 等整行列。
- **GREEN（补丁后，清理 4 条 RED 残留 fixture）**：同命令 → `ok. 1 passed; 0 failed; 0 ignored; 466 filtered out`。
- 中途排错：`require_session` 返回 `Session`（非 `Extension<Session>`），传 `opt_session(&session)` 编译 E0308；改为 `Some(&session)`。首次 apply_patch 在 SQL 行尾写入双反斜杠 `\\` 导致 A GET 500，改为单行 SQL 字符串后 GREEN。
- 全量：`cargo check --tests -p cms_assemble_control` 通过；`cargo test -p cms_assemble_control --lib -- --test-threads=1` → **463 passed / 0 failed / 4 ignored**；`rustfmt --edition 2024 --check lib.rs security_gate_tests_read_a_b1.rs tests_generated.rs` → 0 差异（此前 t481 在 `:1611` 的既有格式差异已由并发提交修平）。

## 结果

- C1 草稿整行导出越权读口已收口：匿名 401、非属主/非管理员 403/404、属主与管理员 200，且响应为显式投影不含 `deleted_at`；`tests_generated.rs` 匿名 401 契约守卫生效，不再允许 route-presence 假阳性。
- 已随 `5a659d843` 分组提交，并经 t628 独立验收 PASS；未触碰 C2 `viewrecord_by_person_u3` / C3 `form_submit`，未触碰工作树既有的 `?? attendance t595` 文件。

## 遗留风险

- `formversion_id`（`lib.rs:5735`）仍沿用 `opt_session` 口径（published 匿名可读、draft 需属主/管理员），与 C1 的「匿名统一 401」不同；若后续统一匿名语义需单独评估前端/API 兼容，本轮不扩范围。
- `x_cms_form_v2.creator` 为空的历史行仅管理员可读，写入侧是否回填 creator 未在本批核实。
