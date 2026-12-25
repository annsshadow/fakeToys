# t647 cms document_search 全文检索 Session 与归属门控

## 元数据（6 项）

- 任务: t647（attempt 2，修 t643 候选 1）
- 日期: 2026-12-24
- 状态: PASS（真库 RED→GREEN + 变异可区分 + cms lib 465/0/4 + search lib 26/0/0 + cargo check --tests 通过 + rustfmt 0 差异）
- 范围: 仅 `oa4rust/backend/crates/cms_assemble_control/`、`oa4rust/backend/crates/search/` 与本台账
- 提交: 追加提交（不改写历史提交）
- 关联: t643 只读巡检候选 1、t590 既有读口门控系列

## 依据

t643 只读巡检报告：`oa4rust/backend/crates/cms_assemble_control/src/routes.rs:264`
`GET /cms_assemble_control/document/search` → `lib.rs:8213 document_search` 仅取
`Extension<Pool>` 与 `Query<HashMap>`，无 Session、无归属门，直接透传
`search::search_documents_smart` 并把 `content` 回给调用方；
`oa4rust/backend/crates/search/src/lib.rs:44 search_documents` 对
`x_cms_document` 的全文检索仅按 `tsquery` 过滤，无 `deleted_at`、
`xdocstatus` 或 `creator_person` 过滤，绕过同 crate 既有
`CMS_DOCUMENT_READ_ALLOWED_SQL`（published 全员可读 / 草稿仅属主或 admin）。
`/cms` 在 RBAC 为 Authenticated，故任意登录用户可搜他人私有草稿正文。
本次参照同 crate `cms_control_dict_list`（`lib.rs:874`）的
`require_session` + `shared::middleware::is_admin` 口径收口。

## 改动

- `oa4rust/backend/crates/cms_assemble_control/src/lib.rs:8213`：`document_search`
  新增 `session: Option<Extension<shared::session::Session>>`，调用
  `require_session(session)?` 与 `shared::middleware::is_admin(&pool, &session.person_unique)`，
  向 `search_documents_smart` 透传 `actor` 与 `admin`。
- `oa4rust/backend/crates/search/src/lib.rs:44`：`search_documents` 与
  `search_documents_smart` 新增 `actor: &str, admin: bool` 参数；SQL 追加
  `AND deleted_at IS NULL AND (xdocstatus = 'published' OR creator_person = $3 OR $4)`，
  并修正两处既有参数解码错：`ts_rank(...)::double precision AS rank`（匹配 `Option<f64>`）
  与 `LIMIT $2::int4`（匹配 `i32`）；同步更新本 crate 2 处单测调用实参。
- `oa4rust/backend/crates/cms_assemble_control/tests/t647_document_search_gate_contract.rs`（新增）：
  真库契约覆盖匿名 401、B 搜 A 私有 canary 无结果且可见 published、
  A 可见自身草稿、admin 可见 A 私有草稿、软删文档不可被检索。

## 验证

- RED（修复前，真库）：`T647_SEARCH_ANON status=200 leaked=false`、
  B/A/admin 均 `200 leaked=false`，契约 FAILED。根因：`search_documents`
  的 `LIMIT $2` 与 `ts_rank` 解码错被 `search_documents_smart` 的
  `unwrap_or_default()` 静默吞掉，接口恒回空列表；修复解码后即暴露真实跨用户泄漏。
- GREEN（修复后）：契约 `1 passed; 0 failed`（匿名 401、B leaked=false、
  A/admin leaked=true）；`cargo test -p cms_assemble_control --lib`
  `465 passed; 0 failed; 4 ignored`；`cargo test -p search --lib`
  `26 passed; 0 failed; 0 ignored`；`cargo check --tests -p cms_assemble_control`
  0 error；`rustfmt --edition 2024 --check` 3 个改动文件 0 差异。
- 变异可区分：临时移除 SQL 的 `deleted_at IS NULL` 与归属谓词及 `$3/$4` 绑定，
  契约失败于 `B 不得搜到 A 私有草稿` 与 `软删除文档不得被检索`，随后已恢复并复测 GREEN。
- 既有路由探针 `tests.rs:140` 与 `tests_generated.rs:5584` 仅断言非 404，
  401 携带 JSON 体，未受影响。
- 测试库使用本地占位连接 `postgres://<user>:password@<host>:<port>/<db>`，
  未将真实地址、端口或凭据写入仓库。

## 结果

`document_search` 与 `search_documents` 具备 Session 门和
`published / creator_person / admin` 归属过滤，匿名 401、B 不含 A 私有正文、
A/admin 200 且软删文档不泄漏；既有全量 lib 测试零回归。
提交仅含本人 cms/search 改动与本台账，未触碰他人 processplatform 与 augmentor 在途文件。

## 遗留风险

- `search_documents_smart` 仍以 `unwrap_or_default()` 吞掉数据库错误，
  故未来 SQL 或列类型再次不兼容时检索会静默返回空列表；建议后续独立任务
  改为显式错误上抛或记录日志，本次保持最小改动未扩面。
- `xdocstatus` 由迁移 101 添加，当前仓库无写入路径，历史既存行若该列为空
  则仅 `creator_person` 匹配者或 admin 可见；若后续引入发布状态写入，
  需同步核对状态枚举值（现假定 `'published'`）。
- `search_documents` 签名变更已同步本仓全部调用点；外部 crate 若新增直接调用
  需传 `actor` 与 `admin`，不可绕过本门控。

## 补记：t661 契约回归修复（t654 独立验收发现）

- 依据：t654 验收发现 `oa4rust/mobile/src/pages/browse/R56.browseDetailHonesty.contract.test.ts`
  仍断言旧 3 参调用 `search::search_documents_smart(&pool, &query, limit)`，
  与 t647 后的 5 参签名不符（vitest 1 failed / 7 passed）。
- 改动：将该断言同步为
  `search::search_documents_smart(&pool, &query, limit, &session.person_unique, admin)`；
  未回退 t647 的 Session 门与 SQL 归属过滤。
- 验证：`pnpm exec vitest run src/pages/browse/R56.browseDetailHonesty.contract.test.ts`
  8 passed / 0 failed；`cargo check --tests -p cms_assemble_control` 通过。
- 结果：契约回归恢复 8/8，安全门保持完整；遗留风险同上，新增外部调用方须同步 5 参签名。
