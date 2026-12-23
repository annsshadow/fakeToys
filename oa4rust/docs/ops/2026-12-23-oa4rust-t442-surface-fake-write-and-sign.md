# t442：surface `/data/job/{job}` 假写收尾与 sign 双删修复台账

## 元数据（6 项）

| 项 | 值 |
| --- | --- |
| 任务 ID | t442（attempt `f20cb252-6a5e-43b9-83eb-c5c44d6d3812`） |
| 负责人 | oa-owner-2 |
| 日期 | 2026-12-23 |
| 提交 | `0a6341c8c`（追加提交，不改写 t459 的 `9874eeab8`） |
| 范围 | `oa4rust/backend/crates/processplatform_assemble_surface/`（仅 oa4rust/） |
| 状态 | C4/C6 完成；C5 已由 t459（`9874eeab8`）完成；无库与有库均实测 |

## 一、依据

- t437 C4/C5/C6 与 t459 独立验收：
  - C4：surface 路由 `PUT /processplatform/assemble/surface/data/job/{job}` 仍绑定只读 `data_job_job`
    （`processplatform_service_processing/src/lib.rs`，仅 `SELECT`），构成 200 假成功；t459 已清掉
    `/data/work/{id}` 的 PUT/POST 假写，但漏掉 `/data/job/{job}` 的 PUT。
  - C5：`data_job_job` 的两段 `Path<(String, String)>` 与 surface 单段路由冲突（t459 已改 `Path<Vec<String>>`）。
  - C6：`sign.rs` 的两条 `mockdeletetoget` 删除 handler：
    均执行两次 `DELETE FROM PP_C_DOC_SIGN WHERE xid = $1`，第二次影响行数为 0，
    导致成功删除后仍返回 `ActionResult::error("sign not found")`。
- 本轮仅处理 t459 之后的剩余缺口，未触碰其他成员未提交文件。

## 二、改动

仅 3 个文件（相对路径）：

1. `oa4rust/backend/crates/processplatform_assemble_surface/src/routes.rs`
   - 删除 `.route("/processplatform/assemble/surface/data/job/{job}", put(data_job_job))`；
     该路径仅保留 GET，未注册方法由 axum 返回 405。
2. `oa4rust/backend/crates/processplatform_assemble_surface/src/sign.rs`
   - 两条 `mockdeletetoget` 删除 handler：改为先 `SELECT` 行，
     无行直接返回 `sign not found`；再 `DELETE` 一次并校验影响行数，成功时返回选中行。
     删除仍受 `u4_require_ppc_person(&pool.0, session, "PP_C_DOC_SIGN", &id)` 属主门约束。
3. `oa4rust/backend/crates/processplatform_assemble_surface/src/security_gate_tests.rs`
   - `t442_data_job_put_is_not_fake_success`：PUT 必须 405（离线 RED：503 → GREEN：405）。
   - `t442_sign_tests::t442_sign_mockdeletetoget_deletes_once_and_returns_success`：
     真库属主会话下断言 `success` 信封、返回 `id` 与行已删除；无库显式跳过并输出可见日志。
   - `t459_data_job_single_segment_reaches_session_gate`：断言兼容有库（200）与无库（503）两种环境，
     仅排除路径提取 400；原断言硬编码 503 在真库 CI 下会误红。
     **t506 返工更正**：该用例父子无库均 503、真库子版 500，无区分力，已删除；
     改由 `t459_data_work_delete_reaches_owner_gate` 钉死真实可达单段路由
     `DELETE /data/work/{id}` 的 500 RED → 401 GREEN（详见 t459 台账）。
     **t535 再更正**：上述「500 RED → 401 GREEN」不成立——父版 `DELETE /data/work/{id}`
     绑只读 `data_work_id`，它自身先过 `u4_session` 同样 401，所以父版也 1 passed，
     该用例无区分力。已在 t535 改为真库内容锚点（非属主 403 不删、属主 200 且
     `deleted_at` 非空；父版属主分支不写库即 RED），详见
     `oa4rust/docs/ops/2026-12-24-oa4rust-t535-t459-m2-discriminating-test.md`。

## 三、验证

- RED（修复前）：
  - 无库：`t442_data_job_put_is_not_fake_success` 期望 405、实际 503（落到只读 handler 的 auth 门）。
  - 真库：`t442_sign_mockdeletetoget_deletes_once_and_returns_success` 期望 `Some("success")`、
    实际 `Some("error")`，消息 `sign not found`。
- GREEN（修复后）：
  - 无库定向：`cargo test -p processplatform_assemble_surface --lib t442` → 2 passed / 0 failed
    （其中 C6 显式跳过并打印 `DATABASE_URL not reachable`）；含
    `RUSTFLAGS="-C link-arg=-Wl,--exclude-all-symbols"` 避开 Windows mingw 链接溢出。
  - 真库定向（Linux 容器 + PostgreSQL 16，迁移后 `DB_REQUIRED=1`）：
    `t442_sign_mockdeletetoget_deletes_once_and_returns_success` → 1 passed / 0 failed。
- 回归：
  - 无库全量 `cargo test -p processplatform_assemble_surface --lib`：
    809 passed / 1 failed / 12 ignored；失败为既有 `dto_contract_id_time_row_other_modules_match_select`。
  - 真库全量（同容器）：807 passed / 3 failed / 12 ignored；
    失败为既有 `dto_contract_id_time_row_other_modules_match_select`、
    `t460_snap_get_read_gate_db_arms`、`u2r_data_work_read_family_enforces_work_owner_real_db`
    （后者仍断言 t459 已删的 `PUT /data/work/{id}` 返回 200）。
  - `rustfmt --edition 2024 --check`（本任务 3 文件）：通过。
  - `cargo clippy -p processplatform_assemble_surface --lib --tests -- -D warnings`：通过。
- 本任务创建的 Docker 容器（`t442-pg`、`t442-rust`）已清理；未留后台服务。

## 四、结果

- C4 剩余口已闭合：`PUT /data/job/{job}` 不再返回 200 假成功，改由 axum 405；
  C5 已由 t459 完成，本轮只做回归验证；C6 两条 `mockdeletetoget` 恢复成功语义且删除一次。
- 有库/无库行为均已实测并如实记录；无库时 C6 显式跳过，不伪装通过。

## 五、遗留风险

1. 全量套件中 3 条既有失败与 t442 无关，分属 DTO 契约、snap 列映射与 t459 遗留断言；
   建议由对应任务单独立项，不要顺手改他人测试。
2. `sign.rs` 的 `SELECT` 与 `DELETE` 两步非事务原子；并发重复删除时第二次影响行数可能为 0
   并返回 `sign not found`，可用单条 `DELETE ... RETURNING` 收口（本轮保持最小修复）。
3. `u4_require_ppc_person` 按 `xid` 查归属而 `DELETE` 按 `xid` 删除；`xid` 非唯一时存在错行风险，
   与 t352 台账中同类风险一致。
