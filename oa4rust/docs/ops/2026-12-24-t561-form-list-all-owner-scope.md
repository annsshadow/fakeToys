# t561 form/list/all 别名补 Session + creator/admin 范围

- 任务: t561
- 日期: 2026-12-24
- 状态: 已修复（真库 RED→GREEN 全量复验）

## 问题

`form_list_all`（`oa4rust/backend/crates/cms_assemble_control/src/routes.rs:478` 的
`GET /form/list/all`）是 `GET /form/list` 的遗留别名（任务描述写
`/cms/assemble/control/form/list/all`，但路由实际挂在根路径：`oa4rust/backend/src/lib.rs:121`
`.merge(cms_assemble_control::router(pool.clone()))`，不存在带前缀路由）。
旧 handler 无 Session，SQL `SELECT ... FROM x_cms_form WHERE deleted_at IS NULL`
全表导出（含可被跨用户读取的 `definition`）。与 t558 已收口的
`cms_control_form_list`（`oa4rust/backend/crates/cms_assemble_control/src/lib.rs:902`）形成同族漂移。

## 修复

`oa4rust/backend/crates/cms_assemble_control/src/lib.rs`（`form_list_all`，约 :5349）：

- 新增 `session: Option<Extension<shared::session::Session>>` 参数并首行 `require_session`（匿名 401）；
- 管理员判据 `shared::middleware::is_admin(&session)`；
- SQL 收口为 `WHERE deleted_at IS NULL AND (creator = $1 OR $2)`，`$1` 为本人标识、非管理员 `$2=false`；
- 保持显式投影 `x_cms_form` 的定义序列化（`form_row_to_json`）不变；
- 补注释“t561: 与 cms_control_form_list 同口径收口”。

## 验证（隔离真库）

环境复用 `t475-pg`（PG16）+ `t481-rust` 容器（工作区快照 `/work`，`DATABASE_URL` 指向 t475-pg）。
新增真库守卫 `security_gate_tests_read_a_b1.rs:b1_cms_form_list_all_requires_session_and_owner_scope`：
匿名 401、B 200 但不含 A 的表单行/`definition` canary、A 与 ADMIN 200 且含表单行。

- RED（HEAD 版 `lib.rs` + 新守卫）：`FAILED ... 匿名 /form/list/all 必须 401: {... "definition":{"canary":"r6a1-t561-definition-canary"} ...}`，left=200 right=401（`security_gate_tests_read_a_b1.rs:1602`），旧实现匿名全表导出 canary。
- GREEN（补丁版）：同用例 1 passed；全量 `cargo test -p cms_assemble_control --lib -- --test-threads=1` →
  457 passed / 0 failed / 4 ignored（含本守卫）；`rustfmt --edition 2024 --check` 0 差异
  （初版 `assert!` 长行格式曾致 --check 失败，已按 rustfmt 展开并重跑全量）。
- 清理：守卫自建 `r6a1-t561-form-*` fixture，绿跑后已删除；早前中断留下的
  `r6a1-t543-form-*`（definition 非 JSON，曾致 400 掩盖 RED）与 `r6a1-t558-*` 残留一并清除。

## 台账文件

本文件 `oa4rust/docs/ops/2026-12-24-t561-form-list-all-owner-scope.md`，随本提交一并落盘。

## 同族仍未收口（本任务仅列明，不扩围）

以下 form 列表/导出 handler 至今无 Session 且按 app_id 全表导出（含 `definition` 或字段定义）：

- `lib.rs:5373 form_list_app_appId`（`GET /form/list/app/{appId}`）
- `lib.rs:5283 form_filter_list`（`routes.rs:714-717`：`form_filter_list_id_next_count_app_appId` 等三个别名）
- `lib.rs:5486 form_formFlag_appinfo_appFlag`（未挂路由，`tests_generated.rs:7445` 注释 not accessible）
- `lib.rs:5408 form_list_formfield_appInfo_appId`、`lib.rs:5416 form_list_id_formfield`（`x_cms_form_field` 全表导出）
- `lib.rs:7064/7072/7080 templateform_list[_category|_mockputtopost]`（`routes.rs:509-511`，`x_cms_form_v2` 全表导出）

对照已收口：`cms_control_form_list`（`lib.rs:902` creator/admin）、`cms_control_view_list` /
`cms_control_xform_list`（`lib.rs:930/942` 管理员）、`form_id`（`lib.rs:5512` `cms_gate_published_read`）。

## 遗留风险

- 上述同族别名仍为“路由存在 + 无鉴权 + 全表导出”形态，须各自立卡收口（Session + creator/admin 或管理员口径），并补真库 RED→GREEN 守卫。
- `form_list_all` 与 `cms_control_form_list` 现在两条 SQL 口径一致，但 `creator` 列在 `x_cms_form` 中的写入侧（建表时 creator 的实际值）若为空或与会话标识不一致，老表单可能仅管理员可见；本次未改写入侧，仅收口读侧。
