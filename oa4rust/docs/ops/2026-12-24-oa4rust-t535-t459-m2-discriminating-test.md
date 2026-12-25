# t535：返工 t507-M2（t459_data_work_delete_reaches_owner_gate 无区分力）台账

## 元数据（6 项）

| 项 | 值 |
| --- | --- |
| 任务 ID | t535（attempt 2 `ac6e8c19-18ed-47fa-acfa-497146663376`，attempt 1 superseded） |
| 负责人 | oa-owner-2 |
| 日期 | 2026-12-24 |
| 提交 | 见本文件所在提交（测试与台账分提交，追加提交不改写历史） |
| 范围 | `oa4rust/backend/crates/processplatform_assemble_surface/src/security_gate_tests.rs`、`oa4rust/docs/ops/2026-12-23-t459-data-work-fake-methods.md`、`oa4rust/docs/ops/2026-12-23-oa4rust-t442-surface-fake-write-and-sign.md`（仅 oa4rust/） |
| 状态 | 完成；重做后的用例在真实父版 RED、子版 GREEN，surface 全量 812 passed / 0 failed / 12 ignored |

## 一、依据

- t507 独立验收 FAIL：`t459_data_work_delete_reaches_owner_gate`（t506 返工
  `bae515457` 写入）在**真实父版**仍 1 passed，不能证明 M2 修复。旧断言只要求
  `DELETE /data/work/{id}` 无会话返回 401。
- 根因复盘（`9874eeab8^` 源码）：父版 `surface/src/routes.rs:864` 把
  `DELETE /data/work/{id}` 绑到只读 `data_work_id`；该 handler
  （`processplatform_service_processing/src/lib.rs`）第一行就是
  `u4_session(session)?`，所以无会话时父版同样 401。旧用例在父版/子版都通过，
  401 只证明「撞上了某个会话门」，不证明请求到达了 `u4_require_work_owner`。
- t530 的 scope-blocked 说明：该返工需要 oa4rust 写权限，转由 oa-owner-2 执行。
- 与 t506 已有改动的关系：t506 的 `bae515457` 只是把旧 job 用例换成 401 断言，
  并更正了根因文字；本任务保留其根因结论（父版不是 500），但替换掉无区分力的
  401 断言，并更正两份旧台账里的「500 RED → 401 GREEN」表述。

## 二、改动

仅 3 个文件（相对路径）：

1. `oa4rust/backend/crates/processplatform_assemble_surface/src/security_gate_tests.rs`
   - `t459_data_work_delete_reaches_owner_gate` 重写为真库内容锚点用例（保留原函数名）：
     无库时显式跳过；seed 一行 `x_work`（`creator='t535-owner'`）；
     - 无会话 DELETE → 401；
     - 非属主会话 DELETE → 403，且 `deleted_at IS NULL`；
     - 属主会话 DELETE → 200 且响应含 `"type":"success"`，行仍在但
       `deleted_at IS NOT NULL`（软删真写）；
     - 清理该行。
   - doc 注释如实记录：旧断言的 401 来自 `u4_session`，父版同样通过，因此无区分力。
2. `oa4rust/docs/ops/2026-12-23-t459-data-work-fake-methods.md`：在「未完成/后续」
   追加 t535 更正，指向本台账。
3. `oa4rust/docs/ops/2026-12-23-oa4rust-t442-surface-fake-write-and-sign.md`：
   更正 t506 的「500 RED → 401 GREEN」表述，追加 t535 再更正。

## 三、验证

隔离环境：Linux rust 1.100 容器 + 独立 PG16 容器（`DB_REQUIRED=1`，`DATABASE_URL`
指向容器内测试库），`cargo run --bin oa4rust -- --migrate-only` → 131 applied。

1. 子版 GREEN（当前代码）：
   `cargo test -p processplatform_assemble_surface --lib t459_data_work_delete_reaches_owner_gate -- --nocapture`
   → 1 passed。
2. 父版 RED（在隔离副本里把 `routes.rs:862` 的 `delete(data_work_id_delete)`
   改回父版绑定 `delete(data_work_id)`，并移除因此未使用的 import；该绑定取自
   `9874eeab8^` 源码原文）：
   → `t459_data_work_delete_reaches_owner_gate` FAILED，panic：
   `assertion left == right failed: 属主应成功：{"...":"forbidden",...} left: 403 right: 200`。
   即父版在属主分支就到不了真实删除语义，重做后的用例有区分力。
3. 恢复绑定后 GREEN 复核：`t459_data_work_delete_reaches_owner_gate`、
   `t459_data_work_write_methods_are_not_fake_success`、`t442_data_job_put_is_not_fake_success`
   → 3 passed。
4. 全量回归：`cargo test -p processplatform_assemble_surface --lib -- --test-threads=4`
   → 812 passed / 0 failed / 12 ignored。
5. `rustfmt --edition 2024 --check`（改动文件）通过；
   `cargo clippy -p processplatform_assemble_surface --all-targets -- -D warnings` 通过。
6. 宿主 `cargo check -p processplatform_assemble_surface --tests` 通过。
   说明：契约里的 `cd oa4rust && cargo check --tests` 在仓库不可直接执行——
   `oa4rust/` 下没有 Cargo.toml，workspace 根是 `oa4rust/backend`，故按后者运行。

## 四、结果

- `t459_data_work_delete_reaches_owner_gate` 不再是「无区分力」的证明：它现在
  同时钉住 401 / 403 不变量与属主软删真写，且在真实父版绑定下实测 RED。
- t506 的根因结论保留，401-only 断言与两份旧台账的误导性表述已更正。
- 未改生产 handler 逻辑。

## 五、遗留风险

- 父版 RED 是在隔离副本中通过恢复父版路由绑定复现的（绑定取自 `9874eeab8^`
  原文），不是直接在父提交上编译；验收者可照第三节命令复核。
- 该用例依赖真实库（无库跳过），与同文件其它带库用例一致；CI 需 `DB_REQUIRED=1`
  才能保证不静默跳过。
- 隔离容器 `t535-rust` / `t535-pg` 与 `D:/tmp/t535-work` 在完成后清理。
