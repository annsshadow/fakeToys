# t94 — oa4rust 全 crate 既有失败 u2_contract 根因定位与修复

## 结论
- 失败用例：`tests::u2_contract::u2_work_create_via_process_path_bootstraps_instance`（`oa4rust/backend/crates/processplatform_service_processing/src/tests.rs:1641`，断言 `:1681`「有效会话创建工作应放行」left 500 / right 200）。
- 根因：**测试库 schema 漂移，不是业务代码缺陷**。t31/migration 127 给 `x_work` 加了 `idempotency_key` 列与部分唯一索引，生产 `u2.rs:2374-2377 work_start_impl` 无条件写入该列；而 `tests.rs` 的 `ensure_schema` 仍按迁移 079/020 自举，只补了迁移 119 的投影列（`ensure_projection_columns`），未补迁移 127 的 DDL。共享 `oa4rust` 库停在迁移 124（schema_migrations 126 条，最大版本 `124_drop_redundant_prefix_indexes.sql`），从该库克隆的 t59/t77/t87 测试库因此稳定复现 `column "idempotency_key" of relation "x_work" does not exist` → `AppError::internal_with_source` → HTTP 500。生产 `main.rs:129` 启动即跑全量迁移，真实部署不受影响。
- 修复：`tests.rs` 新增 `static IDEMPOTENCY_DDL: tokio::sync::OnceCell<()>` + `ensure_idempotency_key_column`，镜像迁移 127 两条幂等 DDL（`ALTER TABLE x_work ADD COLUMN IF NOT EXISTS idempotency_key VARCHAR(255)`、`CREATE UNIQUE INDEX IF NOT EXISTS uq_x_work_creator_idempotency_key ON x_work (creator, idempotency_key) WHERE idempotency_key IS NOT NULL`），在 `ensure_schema` 中于 `ensure_projection_columns` 之后调用。与 t8 一致用进程级 OnceCell 避免并发 DDL 锁/schema cache 竞争（42703 → 500）。未改生产代码、未削弱任何断言。

## 取证路径
- 全新全量迁移库 `oa4rust_t94`（129 条迁移 SQL，schema_migrations 129 条）两轮 `--release --test-threads=4` 均 312 passed / 0 failed / 67 ignored，无法复现。
- 从共享 `oa4rust` 克隆 `oa4rust_t94_clone`（`CREATE DATABASE ... TEMPLATE oa4rust`，停在迁移 124）稳定复现 311 passed / 1 failed / 67 ignored，失败名与 t59/t87 完全一致。
- 直接 psql 复现生产 INSERT：`INSERT INTO x_work (..., idempotency_key) ... ON CONFLICT (creator, idempotency_key) WHERE idempotency_key IS NOT NULL DO NOTHING` 报 `ERROR: column "idempotency_key" of relation "x_work" does not exist`。
- `git grep x_work.idempotency_key` 确认仅本 crate 使用。

## 验证（容器 oa4rust-t115-rust，rustc 1.100.1，cargo /usr/local/cargo/bin/cargo）
- RED：`cargo test --release -p processplatform_service_processing --lib -- --test-threads=4` on `oa4rust_t94_clone` → 311 passed / 1 failed（`u2_work_create_via_process_path_bootstraps_instance` 500 vs 200）。
- GREEN：同一命令 on `oa4rust_t94_clone` → 312 passed / 0 failed / 67 ignored；`--test-threads=1` → 312 passed / 0 failed；全新库 `oa4rust_t94` → 312 passed / 0 failed；`cargo fmt -p processplatform_service_processing -- --check` 通过；`u2::work_idempotency_tests -- --ignored --test-threads=1` on 陈旧库 → 7 passed / 0 failed。
- 备注：全量 `--ignored` 在陈旧克隆库上另有 6–8 条 automation_outbox 用例失败，系历史遗留 `x_automation_rule`/`x_automation_outbox` 行污染（`no_rules_enqueues_nothing` left 2 right 0），与本任务无关，也不属于常规用例范围。

## 遗留风险
- 测试库自举 DDL 只镜像迁移 127；未来新增生产必需列仍需在 `ensure_schema` 补齐（或统一改为从全量迁移库建测试库）。共享 `oa4rust` 库本身未做迁移（未直接修改他人/共享数据），仍停在 124。
