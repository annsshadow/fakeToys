# t500：snap 读门列名与 service 旧 503 断言修复台账

## 元数据（6 项）

| 项 | 值 |
| --- | --- |
| 任务 ID | t500（attempt `96ac9b92-2483-4f76-8b70-b826fdd73c53`） |
| 负责人 | oa-owner-2 |
| 日期 | 2026-12-24 |
| 提交 | 见本文件所在提交（追加提交，不改写历史） |
| 范围 | `oa4rust/backend/crates/processplatform_assemble_surface/src/snap.rs`、`oa4rust/backend/crates/processplatform_service_processing/src/tests.rs`（仅 oa4rust/） |
| 状态 | 完成；surface 全量父基线 807 passed / 3 failed / 12 ignored → 修复后 808 passed / 2 failed / 12 ignored；snap 门模块 3 passed；service 目标用例 1 passed |

## 一、依据

- t480 FAIL F1：`snap_u2_get`（`snap.rs:56`）用 `row.get("work")` 取列，但 `U2_SNAP_COLS`
  （`snap.rs:513-515`）投影的是 `"xwork"`，`SnapRow::from_row`（`dto/snap.rs:45`）也读 `"xwork"`。
  真库下 `t460_snap_get_read_gate_db_arms` 直接 panic：`error retrieving column work: invalid column work`，
  同模块的 t441 C1（无会话先 401）四档契约因此无法闭环。
- t480 FAIL F2：`processplatform_service_processing/src/tests.rs:224`
  `test_get_process_instance_route_exists` 仍断言旧行为 503，而该路由已先过会话门，
  实际无会话为 401（同文件 execute/cancel 的兄弟用例早已改为 401）。

## 二、改动

仅 2 个文件（相对路径）：

1. `oa4rust/backend/crates/processplatform_assemble_surface/src/snap.rs`
   - `snap_u2_get`：`row.get("work")` → `row.get("xwork")`（与 SELECT 投影和 DTO 映射一致），
     并把「xwork（别名 work）」的误导性注释改为「xwork 可空，对外 JSON 键才是 work」。
2. `oa4rust/backend/crates/processplatform_service_processing/src/tests.rs`
   - `test_get_process_instance_route_exists`：`SERVICE_UNAVAILABLE` → `UNAUTHORIZED`，
     并注明「查询他人实例是归属读，路由存在且先过会话门 → 无会话 401」。

未改任何无关代码；未触碰工作树中其他成员的未提交文件。

## 三、验证

真库环境：Linux 容器 `rust:1.100-bookworm`（共享 PG16 容器网络命名空间），
独立 `CARGO_TARGET_DIR=/target-t500` 避免 rlib 串扰；PG 由全部迁移在一个会话内按序应用建好。

- RED（修复前）：
  `cargo test -p processplatform_assemble_surface --lib t460_snap_get_read_gate_db_arms`
  → panicked at `snap.rs:56:47` `invalid column work`；0 passed / 1 failed / 821 filtered out。
- GREEN（修复后）：
  - `cargo test -p processplatform_assemble_surface --lib t441_snap_gate_tests`
    → 3 passed / 0 failed（t441 C1、t460 NULL xwork、t460 真库四档）。
  - `cargo test -p processplatform_service_processing --lib test_get_process_instance_route_exists`
    → 1 passed / 0 failed。
- surface 全量（同一 HEAD、同一 target dir 对照）：
  - 父基线（`git archive HEAD oa4rust/backend` 到容器 `/parent` 后跑）：
    807 passed / 3 failed / 12 ignored。失败：`dto_contract_id_time_row_other_modules_match_select`、
    `t460_snap_get_read_gate_db_arms`、`u2r_data_work_read_family_enforces_work_owner_real_db`。
  - 带本修复：808 passed / 2 failed / 12 ignored。差值恰好为 +1（t460 真库用例转绿），无新增失败。
  - 余下 2 个失败均与本次改动无关且父基线即失败：
    `dto_contract...`（t460 台账已记的既有失败）；`u2r_data_work_read_family...`
    （`tests_u2.rs:3019` 断言 PUT 200，实际被假写别名治理为 405）。
  - t480 报告的 803/5/12 是更早快照；当前 HEAD 的实测父基线是 807/3/12。
- `rustfmt --edition 2024 --check`（1.11.0-stable）对两文件通过。
- `cargo clippy -p processplatform_assemble_surface --lib --tests -- -D warnings` 与
  `cargo clippy -p processplatform_service_processing --lib -- -D warnings` 均通过。
  注意：service 的集成测试目标 `tests/nullable_create_time.rs` 在父基线即编译失败
  （E0061，函数要 3 参只给 2 参），与本任务无关，未修。

## 四、结果

- F1：snap 读门不再 panic，NULL xwork 仍按「无归属只允许 admin」fail-closed 403，
  绑定 work 的四档（401 / 非属主 403 / 属主 200 / admin 200）全部通过。
- F2：service 路由用例与 execute/cancel 同口径断言 401。
- surface 全量相对父基线仅 +1 passed，零回归。

## 五、遗留风险

- 本台账不构成对 t480 的复审通过：F1/F2 是否闭环需由 t480 复审者确认。
- `u2r_data_work_read_family_enforces_work_owner_real_db`（405 vs 200）与
  `dto_contract_id_time_row_other_modules_match_select` 在父基线即失败，不属本任务范围，未处理。
- 首次全量运行时工作树含其他成员未提交改动，故重跑；最终计数取自干净 HEAD + 本任务 2 个文件。
- 本任务创建的 `t500-pg` / `t500-rust` 容器收尾删除；未触碰其他成员的容器。
