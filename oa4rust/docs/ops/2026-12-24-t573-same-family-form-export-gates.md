# t573 同族 form 导出读口收口（t561 台账 5 处复核）

## 元数据（6 项）

- 任务: t573（attempt 1；t586 按 t581 F2/F3 补齐五段式与 HEAD 行号）
- 日期: 2026-12-24
- 状态: PASS（t573 当时真库 RED→GREEN + 全量 lib 460/0/4；t586 后当前读数 461/0/4；t607 另收口 v2 运行时读口，见「后续更新」）
- 范围: 仅 `oa4rust/`（cms_assemble_control 五处 form 导出读口及本台账）
- 提交: 追加提交（不改写历史提交；t573 原提交 c730dabc8147ca94e6b7da3327c0ff2c1d42d2ea；t586 后续提交 1286a37ff4d7ebdbe8a4a2cffcf73b0ecf8be5478；t607 见「后续更新」）
- 关联: t561 台账、t581 独立验收（F2/F3）、t586 台账复核、t587 验收（F1/F2/F3）、t607 v2 运行时读口收口

## 依据

t561 台账列出 5 处同族 form 导出读口，由 t573 逐处复读 `routes.rs` 可达性、`lib.rs` 鉴权与 SQL 投影后收口；其中 #3 无路由可达，属路由可达性误报，但按同款 SQL 防御性收口。下述行号均按当前 HEAD 重新钉准。

## 改动

### 五处逐一核实结论

| # | 家族 / handler | 实际路由（routes.rs） | 可达性与风险 | 处置 |
|---|---|---|---|---|
| 1 | `form_list_app_appId`（`lib.rs:5388`） | `GET /form/list/app/{appId}`（`:479`） | 可达；无 Session，按 app_id 导出 `definition` | 已修：`require_session` + `creator/admin` + 显式投影 |
| 2 | `form_filter_list` + 4 wrapper（`lib.rs:5283,5316,5326,5336,5346`） | `PUT /form/filter/list/{id}/{next\|prev}/{count}/app/{appId}` 与 `POST .../mockputtopost`（`:714-717`） | 可达；无 Session，按 app_id 导出 `definition` | 已修：4 wrapper 透传 Session → `form_filter_list` 同口径收口 |
| 3 | `form_formFlag_appinfo_appFlag`（`lib.rs:5528`） | **无路由**（未出现在 `routes.rs`；`tests_generated.rs:7445` 标注 `SKIPPED: not accessible`） | 不可达 HTTP，原清单属“路由可达性误报”；但存在同款无门全表 SQL，一旦后续挂路由即成漏洞 | 防御性收口（同 `form_list_app_appId` 口径）；未提供 HTTP 用例，理由：无路由 |
| 4 | `form_list_formfield_appInfo_appId` / `form_list_id_formfield`（`lib.rs:5420,5429`） | `GET /form/list/formfield/appInfo/{appId}`、`:481`；`GET /form/list/{id}/formfield`、`:481` | 可达；无 Session，`SELECT * FROM x_cms_form_field` 整表导出；该表本身无 `creator` 列 | 已修：新增 `form_field_list_scoped`，`JOIN x_cms_form xf ON xf.id = f.form_id` 按 `xf.creator = $1 OR $2` 收口，显式投影 7 列 |
| 5 | `templateform_list` / `_category` / `_category_mockputtopost`（`lib.rs:7112,7121,7130`） | `GET /templateform/list`、`:509`；`GET/PUT /templateform/list/category`、`:510,740`；`POST /templateform/list/category/mockputtopost`、`:511` | 可达；无 Session，`SELECT * FROM x_cms_form_v2` 整表导出（含 `definition`） | 已修：新增 `templateform_list_scoped`，`require_session` + `creator/admin` + 显式投影 7 列，保留原 `legacy_success` 信封与列名 |

## 验证（t573 当时隔离真库 PG `t475-pg` + Rust 容器 `t481-rust`）

新增 3 条真库守卫（`security_gate_tests_read_a_b1.rs`），每条覆盖匿名 401、B 200 且不含 canary/ID、A 与管理员 200 且含 ID：

- `b1_cms_form_list_app_and_filter_scope`：覆盖上表 #1、#2 共 5 个 (method, uri) 组合。
  - RED（HEAD `lib.rs`）：`:1664` 匿名 `GET /form/list/app/r6a1-t573-app` 200 且导出 `r6a1-t573-form-canary`（left=200/right=401）。
  - GREEN：1 passed。
- `b1_cms_form_field_list_owner_scope`：覆盖 #4 两条 GET。
  - RED（HEAD `lib.rs`）：匿名 `GET /form/list/formfield/appInfo/r6a1-t573-app` 200 且导出 `r6a1-t573-field-canary`。
  - GREEN：1 passed。
- `b1_cms_templateform_list_owner_scope`：覆盖 #5 四个 (method, uri) 组合。
  - RED（HEAD `lib.rs`）：匿名 `GET /templateform/list` 200 且导出 `r6a1-t573-template-canary`。
  - GREEN：1 passed。

既有测试守卫同步：`tests_u2.rs:642` `u2_form_contract_roundtrip_real_db` 原以匿名访问 `/form/list/app/{appId}` 期望 200（旧口径），现补匿名 401 断言并改用 `Some(session(OWNER))` 读属主表单，避免 `Option::unwrap()` 误崩。

全量复验：`cargo check --tests` 通过；`cargo test -p cms_assemble_control --lib -- --test-threads=1` → **460 passed / 0 failed / 4 ignored**；`rustfmt --edition 2024 --check lib.rs security_gate_tests_read_a_b1.rs tests_u2.rs` → 0 差异。

## 结果

- t581 独立验收对代码修复与真库 RED→GREEN / 全量 **460/0/4** 判定 PASS；这是 **t573 当时**读数，不是当前读数。
- t586 提交 `1286a37ff` 同时修改 `lib.rs`（`form_get_with_appinfo_u3` 收口 +7/-2）、`security_gate_tests_read_a_b1.rs`（新增守卫 +50）与本台账（+32/-15），并非「仅补台账，不改源码」；t586 后当前复跑全量 lib 为 **461/0/4**（t586 台账 :64）。
- 上表及下列行号按 **t586 提交前父基线** `7382ba9e6`（非 t586 实际提交；t586 实际提交为 `1286a37ff`）重钉；`security_gate_tests_read_a_b1.rs` 三条守卫断言行分别为 `:1664`、`:1725`、`:1788`；`tests_u2.rs:707` 为匿名 401 断言。后续 t607 在 `form_runtime_by_id` / `form_runtime_by_document` 前新增门控使 `lib.rs` 行号整体后移约 36 行，引用时应以对应提交为准。

## 遗留风险

- `form_list_all`（`lib.rs:5356`）与 `cms_control_form_list`（`lib.rs:902`）已由 t561/t558 收口。
- `form_id` / `anonymous_form_id`（`lib.rs:5502,5560`）与 `templateform_id`（`lib.rs:7167`）已由 `cms_gate_published_read` 收口（published 可读、draft 仅属主/管理员）。
- **勘误（t587 F1/F2，已由 t607 修复）**：原表述将 `anonymous_form_v2_*` 系列定性为「运行时路径，非管理态表单定义导出，本批不触及」与事实相反。`form_runtime_by_document` / `form_runtime_by_id` 直接从 `x_cms_form` 查询并返回完整 `definition`（含 `pcData` / `mobileData`），8 条 v2 运行时读口（`/anonymous/form/v2/{id}`、`/anonymous/form/v2/{id}/mobile`、`/anonymous/form/v2/lookup/document/{docId}`、`_mobile` 与 4 条 `/form/v2/...`）在 t607 前既无 Session 也无 status/creator 门；t587 真库实证已登录 B 可读 A 的 draft canary，匿名亦 200 返回 definition。在 t607 修复落地并加守卫前，风险为**未收口的 draft 表单定义导出**，不得以 PASS/仅遗留提示结案。
- 风险提示：`x_cms_form.creator` 为空的历史行现在仅管理员可见；写入侧是否回填 creator 未在本批改动。
- t581 F1 另见 t586 对 `form_get_with_appinfo_u3`（`lib.rs:12746`，`routes.rs:711`）的 Session + creator/admin 收口与真库守卫。

## 后续更新（t587 / t607）

- t587（verification-round-2）以 F1 blocker / F2 high / F3 medium 拒绝，要求修正上述 v2 定性、修复运行时读口并更新本台账读数与 HEAD 口径。
- t607 在 `form_runtime_by_id`（当前 `lib.rs:5236`）与 `form_runtime_by_document`（`:5265`）统一补 `require_session` + `cms_gate_published_read("x_cms_form", ...)`，8 个 v2 handler（`:5494,5504,5514,5524,5665,5675,5685,5695`）透传 Session；draft 仅 creator/admin 可读，mobile/desktop 同口径；同步更新 `tests_generated.rs` 8 条匿名 401 断言、`tests_u2.rs` 两条既有匿名调用及 `security_gate_tests_read_a_b1.rs:2048` 新增真库守卫 `b1_cms_form_v2_runtime_reads_require_session_and_owner_scope`（覆盖 8×draft + 8×published 路由）。
- t607 真库 RED→GREEN 与全量读数以 t607 提交与台账为准。
