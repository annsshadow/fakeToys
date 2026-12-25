# t460：snap 可空 xwork 收敛与 M5 测试守卫闭环

## 1. 改动内容

- `oa4rust/backend/crates/processplatform_assemble_surface/src/snap.rs`
  - 新增 `snap_work_read_access(pool, client: Option<&C>, session, work_id: Option<&str>)`：`work_id` 非空时复用 `u4_work_read_access`（admin / 发起人 / task 参与人），缺失时仅 admin 放行，其余 `Forbidden`；`is_admin` 在 `pool.get` 失败时 fail-closed。
  - `snap_u2_get` 将 `let work_id: String = row.get("work")` 改为 `let work_id: Option<String> = row.get("work")`，消除 065 迁移中可空 `xwork`（`dto/snap.rs:19` `Option<String>`）触发的 `row.get` panic 500；非 admin 访问无 work 绑定快照稳定 403。
  - `t441_snap_gate_tests` 新增 `t460_null_work_snapshot_is_admin_only_fail_closed`（离线）与 `t460_snap_get_read_gate_db_arms`（真库可用时跑 401/403/200 全臂）。
- `oa4rust/backend/crates/processplatform_assemble_surface/src/tests_u2.rs`
  - `u2_snap_get_reachable:36-42`、`u2r_phase_c_snap_routes_reachable:291-300` 两处对已加会话门的 snap GET 断言由 `503 SERVICE_UNAVAILABLE` 修正为 `401 UNAUTHORIZED`，并补注释说明后续未门控列表路由仍断言 503（M5 测试守卫闭环）。

## 2. 参考依据

- t454 M3：`snap.rs:25` 对可空 `xwork` 直接 `row.get::<String>("work")` 会 panic 500；M5：t441 仅 401 臂，缺 403/属主/admin 真库臂。
- `migrations/065_process_surface_u2_tables.sql:14-47` `"xwork" TEXT` 可空；`dto/snap.rs:19,45` `work: Option<String>`；`guards.rs:130-152` `u4_work_read_access`；`shared_http/src/middleware/rbac.rs:68` `is_admin`。

## 3. 验证方式

- `RUSTFLAGS="-C link-arg=-Wl,--exclude-all-symbols" cargo test -p processplatform_assemble_surface --lib t460` → 2 passed；`t441` → 3 passed（含 2 个 t460）。
- `RUSTFLAGS="-C link-arg=-Wl,--exclude-all-symbols" cargo test -p processplatform_assemble_surface --lib` → 808 passed; 2 failed; 12 ignored；2 项失败均非本改动引入（见 §5）。
- `rustfmt --edition 2024 --check crates/processplatform_assemble_surface/src/snap.rs` 通过。

## 4. 实际结果

- 无 DB 环境下真库臂输出 `[DB SKIP] PostgreSQL 不可用` 并跳过，离线 fail-closed 臂全绿；两项 snap 401 守卫已由红转绿。
- 本次仅提交 `snap.rs` 与 `tests_u2.rs` 两文件，未夹带并发任务在途的 `security_gate_tests.rs` 改动。

## 5. 遗留风险

- 真库 403/200 臂尚未在 CI/本地 PG 实跑（本机无 PG），需 t478 独立验收在 DB 环境执行。
- 基线既有失败（与 t460 无关）：`dto::idtime::dto_contract_tests::dto_contract_id_time_row_other_modules_match_select`（`dto/contract.rs:243`，SELECT 归一化别名仅 `["person"]`）；以及并发任务 t442 在途 `t442_data_job_put_is_not_fake_success`（`security_gate_tests.rs:3224`，PUT 期望 405 实际 503）。
