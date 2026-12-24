# t664 cms document 列表 6 路由 Session 门与安全投影

## 元数据（6 项）

- 任务: t664（attempt 2，修 t659 候选 2）
- 日期: 2026-12-24
- 状态: PASS（真库 RED→GREEN + cms lib 465/0/4 + cargo check --tests -p cms_assemble_control 通过 + rustfmt 0 差异）
- 范围: 仅 `oa4rust/backend/crates/cms_assemble_control/` 与本台账
- 提交: 追加提交（不改写历史提交）
- 关联: t659 只读巡检候选 2、t647 全文检索门控、t638 系列

## 依据

t659 只读巡检候选 2：`oa4rust/backend/crates/cms_assemble_control/src/routes.rs:661-671`
的 6 个 document 列表 handler 只取 `Extension<Pool>`，无 Session：
`document_draft_next_u3`（原 lib.rs:12151）、`document_filter_next_u3`（原 12165）、
`document_filter_prev_u3`（原 12179）、`document_filter_paging_u3`（原 12221）、
`document_cipher_filter_list_page_size_size`（原 3563）及其 `_mockputtopost` 别名。
匿名或任意登录用户 PUT 可 200 拿到 `x_cms_data_document` 全表（含 `content`，
草稿尚未发布也照吐）与 `x_cms_document_cipher.cipher_text`。
同 crate 已有 `CMS_DOCUMENT_READ_ALLOWED_SQL`（published 全员可读 / 草稿仅 creator
或 author 本人 / admin）与 `shared::middleware::is_admin`、`require_session` 可复用；
`document_filter_paging_manager_u3` 已有 `u2_require_admin`，不在本次范围。

## 改动

- `oa4rust/backend/crates/cms_assemble_control/src/lib.rs:492-556`：新增
  `CMS_DOCUMENT_LIST_COLUMNS`（id, app_id, category_id, title, author_id, status,
  publish_time, creator, create_time, is_top, batch_name, form_id）、
  `CMS_DOCUMENT_CIPHER_LIST_COLUMNS`（id, doc_id, person_id, create_time）与
  `list_from_table_columns_legacy`（显式列投影，同 envelope/count 语义）。
- `lib.rs:8753/8757`：新增 `CMS_DOCUMENT_LIST_VISIBLE_SQL` 与
  `CMS_DOCUMENT_CIPHER_LIST_VISIBLE_SQL`（published OR 本人 creator/author OR admin；
  密文列表按 doc 的可见性 EXISTS 过滤）。
- `lib.rs:3628/3648/12249/12270/12294/12346` 的 6 个 handler：加
  `session: Option<Extension<shared::session::Session>>` → `require_session(session)?` →
  `is_admin(&pool,&caller)` → 可见性谓词 + 2 个绑定参数；paging 动态在既有
  `document_filter_where` 的 ORDER BY 前插同款谓词并在原参数后追加 caller/admin。
  列表查询改为 `list_from_table_columns_legacy` 显式列投影，不再回 `content`、`deleted_at`、`cipher_text`。
- `src/tests_u2.rs:1503-1548`（t164）：原地测试调用点补 `test_session(ADMIN)`，不再断言
  `category_name` 额外键，改断言无 `content`/`deleted_at` 并加匿名 401 断言；
  `tests/r600_document_filter_contract.rs:82-86`：paging 调用补 session 参数。
- `tests/t664_cms_document_list_gate_contract.rs`（新增 296 行）：真库契约，
  scratch 库 `oa_t664_cms_doclist` + ALICE/BOB/ADMIN 三身份、A/B 草稿及已发布文档、
  密文行与 canary；覆盖 10 路由匿名 401、B 不得见 A 草稿/密文、A/admin 200、
  next/prev/paging 同口径、安全投影、paging keyword 动态占位不回归。

## 验证（隔离真库）

- RED（修复前 lib.rs，`git show HEAD:...lib.rs` 临时换回，t664 契约）：`0 passed; 1 failed`；
  首个断言 `匿名 PUT /document/draft/list/x/next/10` 实际 200（期望 401），响应
  data 两行含 `"content":"T664_A_DRAFT_CANARY"`（完整 200 泄漏）。已恢复补丁 lib.rs（sha256 15828427a96a94bc…）。
- GREEN（修复后）：`cargo test -p cms_assemble_control --test t664_cms_document_list_gate_contract
  -- --test-threads=1 --nocapture` → `1 passed; 0 failed`（5.26s）；输出
  `T664_DRAFT_B status=200 leaked=false`、`T664_DRAFT_A status=200 leaked=true`、
  `T664_DRAFT_ADMIN status=200 leaked=true`、`T664_CIPHER_A status=200 leaked=true`。
  列表行过滤口径下 B 得 200 空集（无 A canary，无 A id），无单条 404 语义。
- `cargo check --tests -p cms_assemble_control` → Finished dev profile，0 error（44.37s）。
- `cargo test -p cms_assemble_control --lib -- --test-threads=1` → `465 passed; 0 failed; 4 ignored`（8.99s）。
  `cargo test -p cms_assemble_control --tests -- --test-threads=1` → 9 个集成测试文件共 10 项测试全 pass，RC=0。
  `cargo test -p cms_assemble_control --test r600_document_filter_contract` → 2 passed；
  `--test t647_document_search_gate_contract` → 1 passed。
- `rustfmt --edition 2024 --check` 4 个文件 → 0 差异（先 rustfmt 落格式后复检）。
- 测试库使用本地占位连接，未将真实地址、端口或凭据写入仓库。

## 结果

6 条 document 列表 handler 全部具备 Session 门（匿名 401）、归属读门（published 全员 /
草稿仅 creator、author 或 admin）与安全投影（不回 content、deleted_at、cipher_text）。
B 读 A 草稿 canary 不再泄漏（200 空集），A/admin 200 可见；cms lib 全量零回归。
提交仅含本人 cms_assemble_control 4 文件与本台账。

## 遗留风险

- 列表采用行过滤口径（200 空集）而非 403/404，客户端界面上非属主看不到条目；
  需要 403 语义的调用方要另议（本次未改路由契约）。
- `document_filter_paging_u3` 的动态 SQL 占位是手工 `$p1/$p2` 拼接，若未来
  `document_filter_where` 的参数数/顺序变动需同步调整（已以 keyword 契约覆盖）。
- `list_from_table_columns_legacy` 为新增重复实现，未动原有 `list_from_table_filtered_legacy`
  以防影响其他列表；后续可收敛公共实现。
