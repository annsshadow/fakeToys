# t509：REST 基线断言更新与 DTO 契约锚点修复台账

## 元数据（6 项）

| 项 | 值 |
| --- | --- |
| 任务 ID | t509（attempt `4e9b1298-b226-4de1-af1c-df53a8f07bd1`） |
| 负责人 | oa-owner-2 |
| 日期 | 2026-12-24 |
| 提交 | 见本文件所在提交（代码/测试与台账分提交，追加提交不改写历史） |
| 范围 | `oa4rust/backend/crates/processplatform_assemble_surface/src/tests_u2.rs`、`oa4rust/backend/crates/processplatform_assemble_surface/src/dto/idtime.rs`（仅 oa4rust/） |
| 状态 | 完成；t509 三个目标用例 GREEN，surface 全量 812 passed / 0 failed / 12 ignored，fmt/clippy 通过 |

## 一、依据

- t505-1：`tests_u2.rs` 的 `u2r_data_work_read_family_enforces_work_owner_real_db` 仍断言
  `PUT /data/work/{id}` 与 `DELETE /data/work/{id}` 返回 200「只读壳」，与当前路由语义矛盾：
  `routes.rs:429` 只注册了 `get(data_work_id)`，`routes.rs:862` 才是
  `delete(data_work_id_delete)`；`data_work_id_delete`（`processplatform_service_processing/src/lib.rs:2823-2846`）
  经 `u4_require_work_owner`（`:474-496`，读 `x_work.creator`）后执行
  `UPDATE x_work SET deleted_at = NOW() WHERE id = $1 AND deleted_at IS NULL`，是真实软删除写。
- t505-3：`dto/idtime.rs:114-131` 的 `dto_contract_id_time_row_other_modules_match_select`
  对 `keylock_lock` / `keylock_lock_mockputtopost` 直接 `select_aliases(function_body(...))`，
  而 `select_aliases`（`dto/contract.rs:58-99`）取首个 `SELECT ` 匹配，落到的是归属门
  `keylock.rs:44` 的 `SELECT xperson FROM PP_C_KEYLOCK WHERE xid = $1`，不是 `keylock.rs:72`
  的真正投影 `SELECT xid, create_time AS "xcreateTime", update_time AS "xupdateTime" ...`。
- 附带：t508 把 `data.rs` 的 9 个 `mockdeletetoget` 收敛为 1 个共享 core 后，窄三键投影
  数量 66 → 58，`dto_contract_narrow_projections_across_families_match_select` 在 HEAD 上
  已红（期望 66，实际 58），本任务一并校正计数。

## 二、改动

仅 2 个文件（相对路径）：

1. `oa4rust/backend/crates/processplatform_assemble_surface/src/tests_u2.rs`
   - `u2r_data_work_read_family_enforces_work_owner_real_db`：更新注释与断言——
     `PUT` 返回 `METHOD_NOT_ALLOWED`（`routes.rs:429` 只有 GET）；`DELETE` 用不存在的
     work id 时返回 `FORBIDDEN`（先过 `u4_require_work_owner`，`routes.rs:862`）。
   - 新增 `t509_data_work_id_delete_real_write_semantics_real_db`：真库 seed `x_work`
     一行（id/title/process/creator），断言匿名 DELETE → 401；他人 DELETE → 403 且
     `deleted_at` 仍为空；属主 DELETE → 200、`type=success`、`deleted_at` 非空；末尾清理。
2. `oa4rust/backend/crates/processplatform_assemble_surface/src/dto/idtime.rs`
   - keylock 段改为 `let body = function_body(...); let projection = &body[body.rfind("SELECT ")..]`
     后再 `select_aliases(projection, "SELECT ", " FROM PP_C_KEYLOCK WHERE xid = $1")`，
     并加注释说明归属门与投影共用同一终点锚点。
   - `dto_contract_narrow_projections_across_families_match_select` 的 data.rs 期望值
     66 → 58（t508 收敛 9 → 1 个投影）。

## 三、验证

隔离环境：`D:/tmp/t509-work/backend`（选择性复制 21M，排除 target*）；容器网络 `t509-net`，
`t509-pg`（postgres 16）、`t509-rust`（rust 1.100-bookworm，工具链 1.100.1，挂载
`D:/tmp/t480-target` 等）；`MIGRATIONS_DIR=/work/backend/migrations cargo run --bin oa4rust -- --migrate-only`
→ 131 applied。

1. RED（将 `tests_u2.rs` 与 `dto/idtime.rs` 换回 HEAD 版本）：
   `cargo test -p processplatform_assemble_surface --lib -- dto_contract_id_time_row_other_modules_match_select u2r_data_work_read_family_enforces_work_owner_real_db --nocapture`
   → 0 passed / 2 failed：DTO 用例 panic「DTO 字段 "createTime" 在 SELECT 投影中找不到对应别名；
   SELECT 归一化别名 = ["person"]」；REST 用例 panic「PUT 走只读壳 left: 405 right: 200」。
   窄投影计数用例在 HEAD 上同样红（期望 66，实际 58）。
2. GREEN（修复版）：
   `cargo test -p processplatform_assemble_surface --lib -- dto_contract_id_time_row_other_modules_match_select u2r_data_work_read_family_enforces_work_owner_real_db t509_data_work_id_delete_real_write_semantics_real_db --nocapture`
   → 3 passed / 0 failed。
3. 全量回归：`cargo test -p processplatform_assemble_surface --lib -- --test-threads=4`
   → 812 passed / 0 failed / 12 ignored。
4. `rustfmt --edition 2024 --check`（两个改动文件）通过；`cargo clippy -p processplatform_assemble_surface --all-targets -- -D warnings` 通过。

## 四、结果

- REST 基线断言与真实路由/门语义对齐，并补上「soft-delete 真写」的端到端真库用例
  （401/403 不变量 + 属主 200 且 `deleted_at` 非空）。
- DTO 契约锚点改为从函数体最后一个 `SELECT ` 起截取，keylock 归属门不再污染投影断言；
  同时校正 t508 收敛后的窄投影计数，surface 套件恢复全绿。
- 未改动生产 handler 逻辑。

## 五、遗留风险

- 窄投影计数 58 依赖 data.rs 当前形态；若 t508 的共享 core 再被拆分或新增窄投影，需同步更新计数（测试注释已写明）。
- 同文件里其他 agent 的未提交改动（cms 等）未纳入本提交；`cargo fmt --all --check` 当前仍会报 t352 测试文件与 service_processing 的 security_gate_tests.rs，属他人工作树，未处理。
- 隔离容器 `t509-rust` / `t509-pg` 与 `D:/tmp/t509-work` 在完成后清理。
