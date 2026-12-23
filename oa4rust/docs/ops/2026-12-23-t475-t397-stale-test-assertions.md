# t475：更新 t397 安全门后过时的 3 条旧断言

## 1. 改动内容
仅更新 3 个测试文件，不修改任何生产代码与路由：

- `oa4rust/backend/crates/cms_assemble_control/src/tests_u2.rs:798-815`：`u2_appconfig_roundtrip_real_db` 的匿名 `GET /appconfig/{app_id}` 断言由 `200` 改为 `401`，并补 `Some(session("person-admin"))` 的授权读回断言（仍校验 `maxDocs` 等往返字段）。
- `oa4rust/backend/crates/file_assemble_control/src/tests_u2.rs:168-194`：`u2_system_config_read_returns_legacy_success_envelope` 对 `/config/system/config`、`/config/system/config/` 两条路径先断言匿名 `401`，再以 `shared::testing::test_session("person-admin")` 断言 `200` 与 legacy 成功信封。
- `oa4rust/backend/crates/processplatform_assemble_surface/src/tests_u2.rs:3346-3392`：`t102_process_core_updates_require_owner_real_db` 的 cases 补 `method` 字段（read/workcompleted 与 work 分别用 `GET`/`POST`，对齐 `routes.rs:676` 注册），`call_json` 按该 method 发请求，三臂期望恢复为匿名 `401`、属主 `200`、他人 `403`。

## 2. 参考依据
- t397 安全门实施后，匿名 `GET /appconfig/*`、`GET /config/system/config*` 与 `/processplatform/assemble/surface/work/list/application/process/{id}/*`（routes.rs:676）已要求会话；t397 自身补了部分守卫但遗漏上述 3 条旧断言，形成「测试守卫失效」。
- 鉴权辅助函数与既有约定：`shared::testing::test_session("person-admin")`；`cms_assemble_control::security_gate_tests` / `file_assemble_control::tests_u2` 中其余已更新的 401 断言。
- 队长 m08857 指示：「完成真库 RED→GREEN、test 回填、台账、提交。」

## 3. 验证方式
隔离真库快照（`D:/tmp/t475-verify/oa4rust/backend`，131 迁移，PG16 `rust:1.100-bookworm`，`DB_REQUIRED=1`，`--test-threads=1`）：

1. 静态：`cargo check --offline --locked -p cms_assemble_control -p file_assemble_control -p processplatform_assemble_surface --tests`（0 错误）。
2. GREEN（当前 3 个已改断言）：`cargo test --offline --locked --no-fail-fast -p cms_assemble_control -p file_assemble_control -p processplatform_assemble_surface --lib -- --test-threads=1 u2_appconfig_roundtrip_real_db u2_system_config_read_returns_legacy_success_envelope t102_process_core_updates_require_owner_real_db`。
3. RED（在隔离快照内将 3 个 `tests_u2.rs` 换回 `HEAD` 并 `touch` 强制重编，同一真库、同一命令）。

## 4. 实际结果
- `cargo check --tests`：35.11s 通过，0 错误。
- GREEN：3/3 passed（cms 1 passed/451 filtered、file 1 passed/165 filtered、pp 1 passed/821 filtered；单次分别 0.44s / 0.23s / 0.74s）。
- RED：3/3 FAILED，均恰在旧 200/405 断言处：
  - `cms_assemble_control/src/tests_u2.rs:798:9` `assertion left == right failed: appconfig get: {...ExceptionUnauthorized...} left: 401 right: 200`
  - `file_assemble_control/src/tests_u2.rs:179:13` `assertion left == right failed: read must be real: /config/system/config left: 401 right: 200`
  - `processplatform_assemble_surface/src/tests_u2.rs:3365:13` `assertion left == right failed: 匿名 /processplatform/assemble/surface/work/list/application/process/1/t102-work-own left: 405 right: 401`
- 3 文件 diff 共 40 insertions / 12 deletions；仅触碰 `oa4rust/backend/crates/*/src/tests_u2.rs`。

## 5. 遗留风险
- 隔离快照未复制前端源码目录，故 `cms_assemble_control::security_gate_tests::log_family_admin_gate_tests::log_family_frontend_and_backend_routes_are_bidirectionally_covered`（`security_gate_tests.rs:942`「找不到前端源码目录」）在快照全量中失败；多 crate 并发共享同一测试库还造成 `u2-cfg-read-test` 主键冲突与若干读/写用例相互污染，以及既有基线失败 `dto_contract_id_time_row_other_modules_match_select`（`dto/contract.rs:243`）、`t460_snap_get_read_gate_db_arms`。这些均与 t475 的 3 处测试断言改动无因果关系；定向 3 用例在干净库上 3/3 通过且回退 HEAD 3/3 失败。
- 本任务只回填 t397 已识别的 3 条过时断言，未重新审计其它真库用例是否存在类似漂移。
