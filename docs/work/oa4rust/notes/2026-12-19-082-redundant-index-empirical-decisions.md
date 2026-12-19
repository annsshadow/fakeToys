# 5 条冗余索引建议逐条实测：4 条删除、1 条保留

- 日期：2026-12-20（工作树取证时间 2026-12-19）
- 任务：t641（承 t598 note 076 的冗余建议；t639 证明静态推理会漏反例）
- 结论：**删 4 条（迁移 124 + rollback），保留 `idx_x_record_work`**。

## 1. 方法

- 一次性 PG16（55484，用完已删）+ 全部迁移；
- 每张表 **20 万行**（第一轮 2 万行时全部是 µs 级噪声，重做）；`ANALYZE`；
- 每条建议：从源码找真实消费查询 → `EXPLAIN (ANALYZE, BUFFERS, COSTS OFF)` ×6 轮取中位 →
  固定 `SET max_parallel_workers_per_gather = 0`；
- 两态：保留单列索引 vs `DROP INDEX` 后（每个 case 独立 DROP/CREATE，避免上一轮的「忘了重删」）。

## 2. 逐条结论

| # | 索引 | 消费查询（源码） | 有索引 | 删后 | 判定 |
|--:|---|---|--:|--:|---|
| 1 | `idx_auth_person_identity_person` | `express/src/batch_query.rs:177/:467` 的 `pi.person_id` JOIN | 0.139 ms | 0.134 ms（−3.6%） | **删除** |
| 2 | `idx_auth_person_role` | 角色查询 `WHERE person_id = …`（`is_admin` 等） | 0.119 ms | 0.100 ms（−16.3%） | **删除** |
| 3a | `idx_x_cms_commend_doc` | `cms lib.rs:7816` `COUNT(*) … WHERE doc_id = $1 AND deleted_at IS NULL` | 0.062 ms | 0.053 ms（−15.2%） | **删除** |
| 3b | 同上 | `cms lib.rs:7826` 同过滤 + `ORDER BY create_time DESC` | 0.056 ms | 0.052 ms（−6.3%） | **删除** |
| 4 | `idx_x_correlation_from` | `correlation_service_processing/src/u2.rs:140` `WHERE from_type = $1 AND from_bundle = $2` | 2.405 ms | 1.998 ms（−16.9%） | **删除** |
| 5 | `idx_x_record_work` | `x_record WHERE work_id = $1`（record/worklog 族的 work 维度） | 0.109 ms | **0.138 ms（+26.6%）** | **保留** |

- 1–4 的「删后」都**不慢于**有索引时（差异在噪声内或更优）：覆盖索引（PK / 更长复合索引）在两种状态下都被选中，`Index Cond` 相同。
- 5 是反例：删后仍能走 `(work_id, record_type)` 的首列，但耗时从 0.109 升到 0.138 ms（**+26.6% > 10%** 判据）⇒ 不删。

## 3. 实施

`migrations/124_drop_redundant_prefix_indexes.sql`（+ `_rollback.sql`，按原 `pg_indexes.indexdef` 逐字恢复）：

```sql
DROP INDEX IF EXISTS idx_auth_person_identity_person;
DROP INDEX IF EXISTS idx_auth_person_role;
DROP INDEX IF EXISTS idx_x_cms_commend_doc;
DROP INDEX IF EXISTS idx_x_correlation_from;
```

往返验证（同一一次性 PG）：

```
apply 124      → 只剩 idx_x_record_work
--rollback-to 123 --apply → 5 条全在（rollback 文件恢复）
再次 apply     → 只剩 idx_x_record_work
```

`check_migration_order.py` → 0（正向 126 / 回滚 111（配对 111，仅正向 15，仅回滚 0）；正向重号 4 组（allowlist 4 组））。

## 4. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `field_inventory_snapshot.py --check`（surface / cms / mcp） | 0 / 0 / 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 5. 限制

- 合成数据与单查询口径；没有 pg_stat 历史，所以「无其它查询依赖」靠源码消费点 + 两态计划对照，而不是运行统计。
- 第 5 条的 +26.6% 是 0.03 ms 量级的绝对差，但判据是相对值，按要求保留。
- 迁移 124 的回滚只恢复索引，不恢复（无关的）统计信息；重放后建议 `ANALYZE`。
