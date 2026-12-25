# t508：data/work mockdeletetoget 双删恒回 error 修复台账

## 元数据（6 项）

| 项 | 值 |
| --- | --- |
| 任务 ID | t508（attempt `e48b06bb-0c04-4ac5-816a-3473e9040f61`） |
| 负责人 | oa-owner-2 |
| 日期 | 2026-12-24 |
| 提交 | 见本文件所在提交（代码/测试与台账分提交，追加提交不改写历史） |
| 范围 | `oa4rust/backend/crates/processplatform_assemble_surface/src/data.rs`、`oa4rust/backend/crates/processplatform_assemble_surface/src/tests_u2.rs`（仅 oa4rust/） |
| 状态 | 完成；t508 真库用例 RED→GREEN（1 passed），data/work 别名回归含 ignored 4 passed，`cargo fmt --check` 与 `clippy -D warnings` 通过 |

## 一、依据

- t505-2（security 盘点）报告：`data.rs` 中 9 个 `data_work_id[_path0..path7]_mockdeletetoget`
  handler 各自删除两次（共 18 处 `DELETE FROM PP_C_WORK WHERE xid = $1`）：
  第一次 DELETE 删掉 1 行 → 紧接着 `SELECT` 必为 None → 第二次 DELETE 必为 0 行 →
  恒回 `error("work not found")`，但行已经被物理删除。属主看到的是失败，数据却已丢。
- 同一 handler 同时绑定 `GET .../mockdeletetoget` 与 `DELETE ...`（`routes.rs:863`、`:1155-1162`、
  `:1164-1178`），门是 `u4_require_work_actor`（`guards.rs:80`：无会话 401、非属主 403、admin 放行）。
  即 GET 也触发破坏性写（CSRF 维度），本任务先修「双删假成功」，GET 破坏性写按 t282/安全策略另行评估。
- 最小改法参考 `draft.rs:231-233`（先 SELECT → 只删一次 → 0 行才 error，否则 success(row)）
  与 `security_gate_tests.rs:3237` 的既有覆盖形态。

## 二、改动

仅 2 个文件（相对路径）：

1. `oa4rust/backend/crates/processplatform_assemble_surface/src/data.rs`
   - 新增唯一实现 `data_work_mockdelete_core(pool, session, id)`：
     `u4_require_work_actor`（门不变）→ 回读 `SELECT xid,"xcreateTime","xupdateTime" FROM PP_C_WORK WHERE xid = $1`
     → 行不存在回 `error("work not found")` → **只 DELETE 一次** → 影响 0 行才回 error →
     否则 `success(IdTimeRow::from_row(&row))`。
   - 9 个 `data_work_id[_path0..path7]_mockdeletetoget` 原样保留签名（含路径提取器），全部委托 core；
     `DELETE FROM PP_C_WORK WHERE xid = $1` 从 18 处收敛为 1 处。
2. `oa4rust/backend/crates/processplatform_assemble_surface/src/tests_u2.rs`
   - 新增真库用例 `t508_data_work_mockdeletetoget_deletes_once_and_returns_success_real_db`：
     属主插入 `PP_C_WORK`（`xcreatorPerson=t508-owner@u2@P`）后，匿名 GET 401、他人 GET 403 且行仍在、
     属主 GET 200 且 `type=success`、`data.id=xid`、行已删。

未改任何无关代码；未触碰工作树中其他成员的未提交文件。

## 三、验证

真库环境：Linux 容器 `rust:1.100-bookworm`（rust-toolchain 1.100.1，独立 PG16 容器），
源码为隔离副本（排除 `target*`），`MIGRATIONS_DIR` 指向仓库迁移目录跑 `--migrate-only`（131 applied）；
独立 `CARGO_TARGET_DIR` 避免 rlib 串扰。宿主 Windows `cargo test` 因 mingw 链接 printpdf
（`export ordinal too large`）不可用，故按 `run-ci-tests-locally.sh` 的容器路径执行。

- RED（修复前）：
  `cargo test -p processplatform_assemble_surface --lib t508_data_work_mockdeletetoget`
  → 0 passed / 1 failed；panic at `tests_u2.rs:5769`：
  `属主删除成功必须回 success 信封，实际 {"type":"error","message":"work not found",...,"type":"error"}`，
  left `"error"` right `"success"`（且行已被删除，正是 t505-2 所述缺陷）。
- GREEN（修复后）：同一命令 → 1 passed / 0 failed。
- 相邻回归（含 ignored 真库矩阵）：
  `cargo test -p processplatform_assemble_surface --lib surface_data_work -- --include-ignored`
  → 4 passed / 0 failed（`surface_data_work_alias_writes_reject_anonymous`、
  `surface_data_work_delete_alias_owner_gate_lands`（45 档别名属主门）、
  `surface_data_work_touch_alias_owner_write_lands`、`surface_data_workcompleted_touch_alias_owner_gate_lands`）。
- `cargo fmt -p processplatform_assemble_surface -- --check` 通过；
  `cargo clippy -p processplatform_assemble_surface --all-targets -- -D warnings` 通过（exit 0）。

## 四、结果

- 属主 GET `.../mockdeletetoget`：修复前 `type=error` 且行消失；修复后 `type=success`、`data.id=xid`、行删除。
- 无会话 401、非属主 403、admin 放行的门语义不变；45 档工具别名矩阵回归全绿。
- 9 个 handler 共享同一实现，后续不会再出现「只改一个变体」的漂移。

## 五、遗留风险

- **GET 破坏性写未改**：18 个别名仍允许 GET 触发 DELETE（CSRF 维度）。本任务按「最小改法」只修双删；
  前端无 `mockdeletetoget` 调用方（apis 包仅 data/work PUT），但 405 化 GET 会改变既有别名契约并需同步
  `security_gate_tests.rs` 的别名矩阵。建议后续单独立项：GET 别名改 405 或改 POST，并登记 t282 台账。
- 未跑 surface 全量套件（时间/资源代价）；已用定向用例 + 相邻别名矩阵回归覆盖本次改动面。
- 真库验证在容器副本上完成，仓库工作树未跑真库；宿主 Windows 链接限制见上。
