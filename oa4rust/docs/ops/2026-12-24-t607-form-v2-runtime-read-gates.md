# t607 form v2 运行时读口收口与 t573/t587 台账勘误

## 元数据（6 项）

- 任务: t607（attempt 1，修 t587 F1/F2/F3）
- 日期: 2026-12-24
- 状态: PASS（隔离真库 RED→GREEN + 全量 lib 462/0/4 + 工作区 cargo check --tests 通过）
- 范围: 仅 `oa4rust/`（cms_assemble_control v2 运行时读口门控与守卫、t573 台账勘误、本台账）
- 提交: 追加提交（不改写历史提交；基于 t586 提交 1286a37ff4d7ebdbe8a4a2cffcf73b0ecf8be5478）
- 关联: t587 独立验收 F1/F2/F3、t573 台账、t586 台账

## 依据

t587（verification-round-2，verifier sec-doc-audit-magpie）对 t586 提交 `1286a37ff` 独立验收判定 reject，提出三条问题：

- F1（blocker）：`form_runtime_by_id` / `form_runtime_by_document` 的 SQL 仅按 `id` / `deleted_at` 过滤，8 条 form v2 运行时读口（`/anonymous/form/v2/{id}`、`_mobile`、`/anonymous/form/v2/lookup/document/{docId}`、`_mobile`、`/form/v2/{id}`、`_mobile`、`/form/v2/lookup/document/{docId}`、`_mobile`，`routes.rs:483,708-710,757-760` 可达）直接返回 `x_cms_form.definition`；真库实证旧实现下匿名与已登录跨用户 B 均可 200 读到 A 的 draft canary。requiredFix = 统一补 Session + 发布态/属主/admin 门，draft 仅 creator/admin 可读，mobile/desktop 同口径，并补真库守卫。
- F2（high）：t573 台账 :55 将 `anonymous_form_v2_*` 定性为「运行时路径，非管理态表单定义导出，本批不触及」，与 helper 直接返回 `definition` 的事实相反。requiredFix = 明确 v2 运行时读口同样返回 `x_cms_form.definition` 且存在未收口 draft 读取风险，删除失实定性；在修复与守卫落地前不得以 PASS/仅遗留提示结案。
- F3（medium）：t573 台账 :7/:48 写「全量 460/0/4；t586 仅补台账，不改源码」，但 t586 提交 `1286a37ff` 实际改 `lib.rs`（+7/-2）、`security_gate_tests_read_a_b1.rs`（+50）、台账（+32/-15）；当前复跑为 461/0/4；:49 将提交前父基线 `7382ba9e6` 称作 t586 工作区 HEAD。requiredFix = 区分 460/0/4 与 461/0/4、如实记录 t586 改动、钉准 HEAD/父基线语义。

## 改动

- `oa4rust/backend/crates/cms_assemble_control/src/lib.rs`：
  - `form_runtime_by_id`（`:5236`）新增 `Option<Extension<Session>>` + `require_session` + `cms_gate_published_read(&pool, "x_cms_form", id, Some(&session))`：NotFound → `form not found`、Forbidden → `Err(AppError::Forbidden)`、Allowed → 原 `form_runtime_envelope` 查询。
  - `form_runtime_by_document`（`:5265`）同样先 `require_session`，先查 `x_cms_data_document.form_id`（无文档或 NULL → `form not found`），再对 `form_id` 执行 `cms_gate_published_read("x_cms_form", ...)`，Allowed 后按 `form_id` 取 `definition`；连接作用域收窄，门控期间不占连接。
  - 8 个 handler（`:5494,5504,5514,5524` 为 `anonymous_form_v2_*`，`:5665,5675,5685,5695` 为 `form_v2_*`）透传 `session` 到两个 helper；mobile/desktop 仅 `mobile: bool` 参数不同，鉴权口径一致。
  - 注：新增门控行导致后续 `lib.rs` 行号较 t586 提交整体后移（如 `form_get_with_appinfo_u3` 由 12746 移至 12782）。
- `oa4rust/backend/crates/cms_assemble_control/src/security_gate_tests_read_a_b1.rs:2048`
  新增 `b1_cms_form_v2_runtime_reads_require_session_and_owner_scope`：
  真库建 A 的 draft/published 两种 `x_cms_form`（各含 `pcData`/`mobileData` canary）与对应 `x_cms_data_document.form_id`；
  对 8×draft 路由断言匿名 401 且无 canary、B 403/404 且无 canary、A 与 ADMIN 200 且含 canary/form_id；
  对 8×published 路由断言匿名 401、B/A/ADMIN 200 且含 published canary/form_id；末尾清理 fixture。
- `oa4rust/backend/crates/cms_assemble_control/src/tests_generated.rs`：8 个 v2 route-presence 探针
  （`test_anonymous_form_v2_*`、`test_form_v2_*`）由「仅 404 时检查非空体」改为显式断言匿名 `401`。
- `oa4rust/backend/crates/cms_assemble_control/src/tests_u2.rs:724,733`
  `u2_form_contract_roundtrip_real_db` 原匿名调用 `/form/v2/{form_id}` 与 `/mobile` 期望 200；
  补充匿名 401 断言并改用 `Some(session(OWNER))` 读取桌面/移动信封（该文件不在 t607 原声明 inScope 内，但属既有契约守卫同步，须一并更新以避免既有契约测试失效）。
- `oa4rust/docs/ops/2026-12-24-t573-same-family-form-export-gates.md`：
  修正元数据状态/提交/关联；结果段区分 t573 当时 **460/0/4** 与 t586 后当前 **461/0/4**，
  如实记录 t586 同时改源码/测试/台账；将 `7382ba9e6` 明确标注为 **t586 提交前父基线**（实际提交 `1286a37ff`）；
  删除 :55 「非管理态表单定义导出」失实定性并改为 t587 F1 勘误与 t607 修复说明；新增「后续更新」节。

## 验证（t586-pg PG16 隔离真库 + t586-rust 容器，131 迁移）

- RED（HEAD `lib.rs` 旧实现 + 新守卫）：`security_gate_tests_read_a_b1.rs:2116:13`
  `assertion left == right failed: 匿名 GET /anonymous/form/v2/<uuid> 必须 401`，
  实际 `left: 200 / right: 401`，响应体含 `{"canary":"canary-r6a1-t607-draft"}` 完整 definition；清理 RED 残留后恢复修复版。
- GREEN：`cargo test -p cms_assemble_control --lib b1_cms_form_v2_runtime_reads_require_session_and_owner_scope -- --nocapture --test-threads=1` → 1 passed；
  `cargo test -p cms_assemble_control --lib form_v2 -- --test-threads=1` → 10 passed（含 8 个更新后的 `tests_generated` 探针与既有 `b2_cms_form_v2_reads_published_public_and_draft_owner`）。
- 全量：`cargo test -p cms_assemble_control --lib -- --test-threads=1` → **462 passed / 0 failed / 4 ignored**；
  `cd oa4rust/backend && cargo check --tests`（全工作区）→ exit 0；
  `rustfmt --edition 2024 --check` 四个改动 Rust 文件 → 0 差异。

## 结果

- t587 F1（v2 运行时读口泄漏 draft definition）、F2（t573 :55 失实定性）、F3（t573 读数/改动/HEAD 口径）均已闭环。
- 全量 lib 读数链：t573 当时 460/0/4 → t586 后 461/0/4 → t607 后 462/0/4。
- t586 提交 `1286a37ff` 确有源码/测试/台账改动，已如实写入 t573 台账；父基线 `7382ba9e6` 与实际提交不再混淆。

## 遗留风险

- `/anonymous/form/v2/...` 四条路径现统一要求 Session（匿名 401），与 v1 `/anonymous/form/{id}`（匿名可读 published）语义不同；前端生产代码未发现调用 v2 匿名路径，属安全口径收敛，若后续要恢复匿名读 published 需单独评审并同步更新守卫。
- `x_cms_form.creator` 为空的历史行仅管理员可读；写入侧是否回填 creator 未在本批改动。
- 既有 `security_gate_tests_read_a_b1.rs:6` 注释「published 全员（含匿名）可读」描述的是 v1/文档读门，不覆盖本批 v2 运行时读口的 Session 要求；后续清理注释时可一并明确。
- 本批同步修改 `tests_u2.rs` 属 t607 原 inScope 外的最小必要守卫同步，已在此登记供 captain 复核。
