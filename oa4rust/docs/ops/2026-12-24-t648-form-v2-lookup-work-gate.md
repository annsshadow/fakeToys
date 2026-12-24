# t648 表单定义按 work 归属收口（t591-C1 后续巡检）

## 背景与问题
`oa4rust/backend/crates/processplatform_assemble_surface/src/form.rs:54` 的 `form_v2_lookup_workorworkcompleted_workOrWorkCompleted`（`routes.rs:456` `GET /processplatform/assemble/surface/form/v2/lookup/workorworkcompleted/{workOrWorkCompleted}`）无 Session、无归属门，任意登录者甚至匿名请求只要提供有效 `x_work.id`，即可沿 `x_work → x_process_definition → x_cms_form` 取到完整表单定义（`definition_value`，含字段/选项/内部元数据）。同 crate 已有 `u4_require_work_actor` PP_C_WORK 归属门（`:80-86`），但目标 handler 未接入。

## 改动
- `form.rs:54-62`：新增 `session: Option<Extension<shared::session::Session>>` 参数，进入任何 SQL 前调用 `u4_require_work_actor(&pool.0, session, &workOrWorkCompleted).await?`（匿名 401、非属主/非管理员 403、属主与管理员 200）；`_mobile` 变体仅返回 PP_E_FORM IdTimeRow 三列，无定义泄漏，未改。
- `tests_u2.rs:5885-5994`：新增真库守卫 `u2r_form_v2_lookup_work_enforces_work_owner_real_db`，种子 `t648-%` 跨 `pp_c_work`/`x_work`/`x_process_definition`/`x_cms_form`，canary `canary-r6a1-t648-form-definition`；断言匿名 401、他人 403 且不带 canary、属主与管理员 200 且含 canary、不存在 id 匿名 401 / 普通会话 403；末尾清理。
- `tests_generated.rs:5021-5039`：该路由存在性探针由条件 401/200 改为无条件 401（带 session 分支另由 `tests_u2.rs` 真库守卫覆盖）。
- `tests/form_null_process_definition.rs:86-91`：直调 handler 补 `Some(Extension(shared::testing::test_session("admin")))`，保留 NULL `process_definition` 回退路径断言。

## RED → GREEN 证据
- RED（`t586-rust` + `t586-pg` PG16，旧 handler 未加门）：`tests_u2.rs:5947:9` 精确失败 `匿名 /processplatform/assemble/surface/form/v2/lookup/workorworkcompleted/t648-wk-own 必须 401 / left: 200 / right: 401`；`tests_generated.rs:5034` 同时 200 vs 401。首版因 `xcreatorPerson` 未加双引号报 `SqlState(E42703)`，已修正为 `"xcreatorPerson"` 后获得干净 RED。
- GREEN：清理 RED 残留 fixture 后三条定向测试 3 passed / 0 failed / 822 filtered out；全量 `--lib` 813 passed / 0 failed / 12 ignored；集成测试 `form_null_process_definition` 1 passed / 0 failed。

## 验证读数
- `cargo check --tests -p processplatform_assemble_surface`：通过。
- `cargo test -p processplatform_assemble_surface --lib -- --test-threads=1`：813 passed / 0 failed / 12 ignored。
- `cargo test -p processplatform_assemble_surface --test form_null_process_definition`：1 passed / 0 failed。
- `rustfmt --edition 2024 --check` 四个改动 Rust 文件：0 差异。

## 遗留风险与建议
- 同类表单定义读口仍有 `formversion_id`、`formversion_list_form_formId` 匿名可读 published 定义（t591-C1/P3），本轮未触碰。
- 表单定义本身对已发布表单允许全员读取属既有业务口径；本修复只把「任意 work 串起草稿/未发布表单定义」收口到 PP_C_WORK 归属门，后续若需按发布态放行应显式走 `cms_gate_published_read`。
