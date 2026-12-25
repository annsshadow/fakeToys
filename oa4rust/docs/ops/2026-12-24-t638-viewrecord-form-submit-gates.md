# t638 / t634-1+2 `viewrecord_by_person_u3` 与 `form_submit` 读门收口

## 元数据

- 任务: t638（attempt 2 `373241da-b683-4090-89aa-10d5934c2522`）
- 日期: 2026-12-24
- 状态: PASS（真库 RED→GREEN + cms lib 全量 465/0/4 + cargo check --tests + rustfmt 0 差异）
- 范围: 仅 `oa4rust/backend/crates/cms_assemble_control/src/{lib.rs,security_gate_tests_read_a_b1.rs,tests_generated.rs}` 与本台账；未触碰 t634-P3 `formversion_id`
- 关联: t634 只读复核 C2/C3、t623（t591-C1 同族收口）
- 修正: t653 按 t650 复核订正 `viewrecord_by_person_u3` `lib.rs:12985`→`12996`（函数体止 `13022`）、`viewrecord_unread_u3:13000`→`13026`（均按已提交 HEAD 行号）

## 依据

t634 只读复核列出两项 P1/P2 越权读口（均声明 401 于 OpenAPI `lib.rs:8933-8946` / `:10327-10337`）：

1. C2 `lib.rs:12996` `viewrecord_by_person_u3`（`routes.rs:749` `GET /viewrecord/person/{person}`）无 Session，`list_from_table_filtered_legacy` → `lib.rs:442-455 SELECT *` 导出 `x_cms_viewrecord` 整行（含 `deleted_at`）；同 crate `viewrecord_unread_u3:13026` 用 `Extension<Session>` + `session.person_unique` 证明浏览记录为私有语义。
2. C3 `lib.rs:10229` `form_submit`（`routes.rs:587` `POST /form/submit`）无 Session 且不校验 `x_cms_form.status`，`SELECT definition` 后在 `:10290-10291` 回显 draft 必填模块 `label`，匿名可探测他人 draft 字段与表单 ID 存在性；按 `docs/audits/2026-10-14-security-audit-round4.md:864` 属只读挂写方法（只校验不落库）。

## 改动

1. `lib.rs:10229-10321` `form_submit`：新增 `session: Option<Extension<shared::session::Session>>` 与 `require_session(session)?`（匿名 401）；SQL 改为 `SELECT definition, status, creator FROM x_cms_form WHERE id = $1 AND deleted_at IS NULL`；仅 `status == "published"`、`creator == session.person_unique` 或 `shared::middleware::is_admin(&pool, &session.person_unique)` 允许继续，其余与不存在统一 `AppError::BadRequest("form not found")`，避免 ID 存在性 oracle。
2. `lib.rs:12996-13022` `viewrecord_by_person_u3`：新增 `session: Option<Extension<shared::session::Session>>` 与 `require_session(session)?`（匿名 401）；非本人且非管理员返回 `AppError::Forbidden`；以显式投影 `SELECT id, doc_id, view_id, record_data, person_id, create_time FROM x_cms_viewrecord WHERE deleted_at IS NULL AND person_id = $1` 替代 `SELECT *`，保持 `ActionResult::legacy_success(Value::Array(data), count, 0)` 信封与列名兼容。
3. `security_gate_tests_read_a_b1.rs`：新增 `call_json` 测试助手（经 `crate::router` 发 JSON POST 并注入 `test_session`）与两条真库守卫：
   - `b1_cms_viewrecord_by_person_requires_session_and_owner_scope`：断言匿名 401、B 403 且无 canary、A/ADMIN 200 含 canary 与 record_id 且不含 `deleted_at`。
   - `b1_cms_form_submit_requires_session_and_published_gate`：断言匿名 POST draft/published 均 401 无 canary；B 读 A draft 与不存在表单同状态码且均 `form not found`、无 draft label；A/ADMIN 校验 draft 200 且收到 draft canary label；B/A/ADMIN 校验 published 200 且收到 pub canary label。
4. `tests_generated.rs:6043` `test_form_submit` 与 `:6806` `test_viewrecord_by_person_u3`：原 route-presence 条件探针改为无条件断言 `StatusCode::UNAUTHORIZED`；`test_form_submit` 补 `content-type: application/json` 与 `{"formId":"r6a1-probe","data":{}}` 使请求穿透 axum JSON 提取器到达会话门（否则空 body 返回 415）。

## 验证（隔离真库 `t586-pg` PG16 + Rust 容器 `t586-rust`）

- **RED（HEAD `lib.rs`，新守卫）**：`cargo test -p cms_assemble_control --lib -- b1_cms_viewrecord_by_person_requires_session_and_owner_scope b1_cms_form_submit_requires_session_and_published_gate --nocapture --test-threads=1` → `FAILED`：
  - `security_gate_tests_read_a_b1.rs:2425:9` 匿名 POST `/form/submit` 期望 401 实际 `200`，body 含 `canary-r6a1-t638-draft-label 为必填项`；
  - `security_gate_tests_read_a_b1.rs:2349:9` 匿名 GET `/viewrecord/person/r6a1-a` 期望 401 实际 `200`，body 含 `record_data: canary-r6a1-t638-viewrecord` 与 `deleted_at: null`。
- **GREEN（补丁后，清理 1 条 viewrecord + 2 条 form RED 残留 fixture）**：同命令 → `ok. 2 passed; 0 failed; 0 ignored; 467 filtered out`。
- 中途排错：`apply_patch` 对含 `#[axum::debug_handler]` 的 hunk 匹配失败，改用 `edit` 精确替换；`data.len()` 在 `Value::Array(data)` 之后借用报 E0382，先缓存 `let count = data.len() as i64`。
- 全量：`rustfmt --edition 2024 --check lib.rs security_gate_tests_read_a_b1.rs tests_generated.rs` → 0 差异；`cargo check --tests -p cms_assemble_control` 通过；`cargo test -p cms_assemble_control --lib -- --test-threads=1` → **465 passed / 0 failed / 4 ignored**。

## 结果

- C2/C3 两条越权读口均已收口：匿名统一 401，非属主/非管理员得 403 或统一 `form not found`，属主与管理员 200；`viewrecord` 响应改为显式投影不泄漏 `deleted_at`；`form_submit` 不再回显他人 draft 标签，也不再区分越权 draft 与不存在表单。
- `tests_generated.rs` 两条匿名 401 契约守卫已生效，消除 route-presence 假阳性；P3 `formversion_id` 保持既有契约与既有断言未动。

## 遗留风险

- `formversion_id`（`lib.rs:5735`）仍沿用 `opt_session` 口径（published 匿名可读、draft 403），被 `security_gate_tests_read_a_b2.rs:314-320` 锁定为预期契约，与 C1/C2/C3 匿名 401 及 OpenAPI 声明不一致；需 captain 决定是否统一会话要求，非本批范围。
- `form_submit` 目前仅做校验不落库；若将来改为写入真实表单数据，须重新评估权限模型与 CSRF（与 `docs/audits/2026-10-14-security-audit-round4.md:864` 的 false-positive 结论一致）。
