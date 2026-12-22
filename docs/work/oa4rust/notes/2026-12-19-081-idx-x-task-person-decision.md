# idx_x_task_person 冗余实测：不删（有查询变差 >10%）

- 日期：2026-12-20（工作树取证时间 2026-12-19）
- 任务：t639
- 结论：**保留 `idx_x_task_person`，不写删除迁移**。复合索引 121 是**部分索引**，服务不了不带 `deleted_at IS NULL` 的 person 查询；实测这类查询删掉单列索引后变差 **+70.6%**。

## 1. 两条索引的定义与关系（pg_indexes）

```
idx_x_task_person             btree (person)                                          -- 全量
idx_x_task_person_create_time btree (person, create_time DESC) WHERE deleted_at IS NULL  -- 121
```

单列索引是复合索引的**前导列**，但**不是冗余**：部分索引只在查询包含其谓词
（`deleted_at IS NULL`）时可用。凡是 `WHERE person = $1` 而不带该谓词的查询，只能用单列索引。

## 2. 真实消费点（源码证据）

- `processplatform_core_express/src/lib.rs:222`
  `SELECT COUNT(*) as count FROM x_task WHERE person = $1 AND work IS NOT NULL`
- `processplatform_core_express/src/lib.rs:249`
  `SELECT COUNT(*) as count FROM x_task WHERE person = $1`
- 其余 person 相关查询（`surface/task.rs:312/332` 的待办分页、`guards.rs:141` 的 `LOWER(TRIM(t.person))` 表达式）
  要么带 `deleted_at IS NULL`（121 可服务），要么是表达式（两条索引都服务不了）。

## 3. 实测（一次性 PG，30 000 x_task / person-hot 24 000，关并行，6 轮中位数）

| 查询 | 有单列索引 | 删单列索引后 | 差 | 判定 |
|---|--:|--:|--:|---|
| 待办分页（带 `deleted_at IS NULL`） | 0.607 ms | 0.494 ms | −18.5% | 不变差（121 服务它） |
| `COUNT(*) WHERE person = $1` | **1.665 ms** | **2.841 ms** | **+70.6%** | **变差** |
| `COUNT(*) WHERE person = $1 AND work IS NOT NULL` | 3.231 ms | 2.770 ms | −14.3% | 略好（planner 选择差异） |

计划差异：有单列索引时 `Aggregate → Index Scan ... Index Cond: person = ...`；
删掉后同一查询退化为顺序扫描（没有 Index Cond）。

## 4. 决策与后续

- 判据「任何查询变差 >10% 则不删」被 `COUNT(*) WHERE person` 命中（+70.6%）⇒ **保留现状**，无迁移。
- `COUNT(*) WHERE person AND work IS NOT NULL` 在有索引时反而略慢（planner 先按 person 取 24 000 条再过滤）。
  若要同时优化它，可考虑 `(person) WHERE work IS NOT NULL` 的部分索引，但那是**新规则**，本单不做，只记录。
- 冗余建议清单里的其它 5 条（auth_person_identity、auth_person_role、x_cms_commend、x_correlation、x_record）不受本结论影响。

## 5. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 fmt --check` | 0 |
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 0 |
| `field_inventory_snapshot.py --check`（surface / cms / mcp） | 0 / 0 / 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 6. 限制

- 合成数据（3 万行）与单一 person 分布；生产上 x_task 更大时 `COUNT(*) WHERE person` 的差距只会更大（顺序扫描更贵）。
- 没有 pg_stat 历史（一次性库），所以「无查询依赖」无法用统计证明——本单用源码谓词 + 实测计划代替。
