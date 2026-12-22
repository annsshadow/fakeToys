# 丢失更新审计：事务内裸读改写 / check-then-act（t615）

- 日期：2026-12-20
- 范围：`oa4rust/backend/crates/*/src`（排除测试/生成文件）
- 结论：**未发现丢失更新候选；零代码改动**（本 note 之外未写仓库）。

## 1. 方法（脚本，三步扫描，均只看含 `transaction()` 的函数体）

1. **裸读 → 旧值写回**：记录 `let v = …query_one/query_opt(…)`（SQL 不含 `FOR UPDATE/SHARE`）与 `let v = row.get(...)` 的变量，再看后续 `UPDATE …` 的 binds 是否绑定这些变量。
2. **Rust 侧算术 RMW**：`let v = <读来的变量> ± …` 之后再 `UPDATE …` 绑定 `v`（真正的丢失更新形状：在 Rust 里算好新值再写回）。
3. **check-then-act**：`query_opt("SELECT …")` 判存在 → `INSERT INTO <t>` 且无 `ON CONFLICT`。

扫描规模：31 个事务函数。

## 2. 结果与分类

| 类 | 判据 | 结果 |
|---|---|---|
| a) 条件写/SQL 侧原子更新 | `UPDATE … SET x = x + 1` / `WHERE 旧值` + RowsAffected | 安全。实例：`organization_assemble_control/src/lib.rs:2273` `UPDATE x_org_duty SET sort = sort + 1 WHERE id = $1`（SQL 侧自增，无读改写窗口） |
| b) 在 FOR UPDATE 内 | 读在同一事务已锁的行上 | 安全。扫描命中的 `task_complete`（`next_id`、`work_id`）、`task_reject`（`prev_id`）、`work_v2_id_rollback_core`（`cur_id`）、`snap_id_restore`/`workcompleted_flag_rollback`（`work_id`）都属于这一类：值是行键，且行已 `FOR UPDATE` |
| c) 唯一约束/ON CONFLICT 兜底 | INSERT 有唯一键或 `ON CONFLICT` | 安全。check-then-act 扫描 **0** 条「存在性判断 → 无 ON CONFLICT 的 INSERT」 |
| d) 裸读改写（真候选） | 读值 → 修改 → 写回，无锁无条件无唯一兜底 | **0 条** |

第一轮扫描的 8 条「读 → UPDATE」命中，逐条看过后都落在 a/b：写回的是常量状态（如 `SET work_status = 'restored'`）、请求派生值、或行键本身，**没有把读到的值改一改再写回**的。Rust 侧算术 RMW **0** 条。

## 3. 为什么没有可复现候选

丢失更新需要「读到的值参与新值的计算」。本仓的计数型更新都写成 SQL 侧原子表达式（a 类），状态迁移都先 `FOR UPDATE` 或带条件 `WHERE`（b 类），插入都有唯一键/`ON CONFLICT`（c 类）。因此没有可构造的「两条事务交错 → 后写覆盖前写」场景，也就**没有配并发测试与注入反证**（不造假）。

## 4. 限制

- 启发式源码扫描，不是数据流分析：跨函数传递的读值、宏展开体、以及 `row.get` 后在别处计算的变量可能漏判。
- 只扫事务体；事务外的读改写（无并发语义的单条 UPDATE）不在范围内。
- 未跑 fuzz / 并发压测。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

未起一次性 PG（无代码改动，无新增带库测试）。未碰 `.local.keys`，未 git add/commit/push。
