# t658 job_v2 投影与人员视图按 work 归属收口（t643 巡检候选 3）

## 元数据
- 任务：t658（attempt 2）
- 归属子项目：oa4rust
- 日期：2026-12-24
- 风险级别：P1（跨用户任务元数据/令牌泄漏）
- 关联任务：t643（只读巡检）、t647（同批次 cms 检索收口）
- 提交分组：仅 `processplatform_service_processing` crate 与本台账

## 依据
t643 巡检确认 `oa4rust/backend/crates/processplatform_service_processing/src/routes.rs:95`、`:96`、`:169` 映射到 `lib.rs:3268 job_v2_job_person_person_view`、`:3321 job_v2_job_projection`、`:3329 job_v2_job_projection_p2`（共用 `:3290 job_v2_job_projection_core`）。该四个入口均无 `Session` 与归属门，按 `job_id` 从 `x_job` 读取 `work_id` 后直接返回 `activity_token`、`job_status` 或联查 `x_task` 的 `title`/`activity_token`。同 crate `:2754`、`:2779` 已采用 `u4_session` + `u4_require_work_read_access` 范式，构成明确的口径冲突。

## 改动
- `oa4rust/backend/crates/processplatform_service_processing/src/lib.rs`：四个 handler 统一增加 `session: Option<Extension<shared::session::Session>>` 参数，进入 SQL 前调用 `u4_session(session)?`（匿名 401），读取 `x_job.work_id` 后调用 `u4_require_work_read_access(&pool.0, &session, &work_id).await?`（非属主/非管理员 403，属主与管理员 200）；`job_v2_job_projection` 与 `job_v2_job_projection_p2` 透传 session 给 `job_v2_job_projection_core`。
- `oa4rust/backend/crates/processplatform_service_processing/tests/t658_job_v2_projection_gate_contract.rs`：新增真库契约，独立库种子含 `x_work`（归属 ALICE）、`x_task`（active，含任务标题与令牌 canary）、`x_job`（含作业令牌 canary）；对三条 HTTP 路由逐一断言匿名 401 且无 canary、BOB 403 且无 job/task canary、ALICE 与 ADMIN 200 且可见 canary。

## 验证
- 先 RED 后 GREEN：修复前匿名 `person_view` 返回 200 且 `leaked=true`；修复后三路由全部 ANON 401、BOB 403 且无 job/task 泄漏、ALICE/ADMIN 200 可见。
- 变异可区分：临时移除新增的两处 `u4_require_work_read_access` 调用，契约在 `person_view: 非属主 B 须 403` 失败（200 且 `leaked_job=true`）；恢复后复测 1 passed / 0 failed。
- `cargo test -p processplatform_service_processing --lib -- --test-threads=1`：318 passed / 0 failed / 68 ignored。
- `cargo test -p processplatform_service_processing --test t658_job_v2_projection_gate_contract`：1 passed / 0 failed。
- `cargo check --tests -p processplatform_service_processing`：通过。
- `rustfmt --edition 2024 --check` 本次改动的 `src/lib.rs` 与新增契约测试：0 差异；同 crate `src/security_gate_tests.rs:4408`、`:4454` 为既有未提交格式差异，未触碰。

## 结果
四入口已按 PP_C_WORK 归属门收口，匿名无法读取 job/task 元数据，非属主无法跨用户读取；无路由签名破坏（仅经 HTTP 路由可达），无既有测试回归。

## 遗留风险
- 同 crate 其他 `job_v2_*` 路径若后续新增直查 `x_job`/`x_task` 的投影，须复用 `u4_session` + `u4_require_work_read_access`；本轮仅覆盖 t643 列出的三条路由。
- 契约测试使用本地 PostgreSQL 测试实例与占位连接参数（`<TEST_DB_HOST>` / `<TEST_DB_PORT>` / `<TEST_DB_NAME>` 由部署环境注入），未将真实地址或凭据写入仓库。
