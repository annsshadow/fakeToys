# 索引审计第二项：x_task 维护扫描索引已加；x_record 表达式索引可行（未加）；冗余索引部署决策

- 日期：2026-12-20（工作树取证时间 2026-12-19）
- 任务：t602（接 t598 的 note 075）
- 范围：`oa4rust/backend/migrations/`（121 已在前单，122 本单）、本文件

## 1. x_task(task_status, start_time)：已实测，确有收益 → 加索引

查询与调用点：`processplatform_service_processing/src/lib.rs:2413` 的维护批次（每小时）：

```sql
SELECT t.id, t.work, t.person, t.task_status, t.start_time FROM x_task t
  JOIN x_work w ON t.work = w.id
 WHERE t.task_status = 'active'
   AND t.start_time < NOW() - INTERVAL '24 hours'
   AND t.end_time IS NULL
```

现有 `idx_x_task_task_status_pending` 是 `(task_status) WHERE deleted_at IS NULL` 的**部分**索引，
本查询没有 `deleted_at` 谓词 ⇒ 用不上，只能顺序扫全表。

一次性 PG（30 000 行），`EXPLAIN (ANALYZE, BUFFERS, COSTS OFF)`，同一查询：

| 场景 | 方案 | 执行时间 | x_task 部分 |
|---|---|--:|---|
| 均匀分布（各状态 25%） | 无索引 | 5.04 ms | Seq Scan，362 buffers |
| 均匀分布 | `(task_status, start_time)` | 3.14 ms | Bitmap Index Scan |
| 均匀分布 | `(task_status, start_time) WHERE end_time IS NULL` | 2.53 ms | Bitmap Index Scan |
| 真实分布（active 2%、completed 84%…） | 无索引 | 2.46 ms | Seq Scan，395 buffers |
| 真实分布 | `(task_status, start_time)` | 1.12 ms | Bitmap Index Scan |
| 真实分布 | `(task_status, start_time) WHERE end_time IS NULL` | **0.94 ms** | Index Scan，500 buffers |

两种分布下都有 2–2.6 倍的稳定收益，且收益随 `x_task` 增长而扩大（顺序扫描是 O(N)，索引是 O(命中行)）。
取实测更好的部分索引形态（`end_time IS NULL` 正是「未办结」，与查询谓词一致）。

`migrations/122_x_task_status_start_time_index.sql`（+ `_rollback.sql`）：

```sql
CREATE INDEX IF NOT EXISTS idx_x_task_task_status_start_time
  ON x_task (task_status, start_time) WHERE end_time IS NULL;
```

在一次性 PG 上应用并验证到：

```
CREATE INDEX idx_x_task_task_status_start_time ON public.x_task USING btree (task_status, start_time) WHERE (end_time IS NULL)
```

`check_migration_order.py` → 0（正向 124 / 回滚 109（配对 109，仅正向 15，仅回滚 0））。

## 2. x_record 的表达式过滤：**可行且效果很大，但本轮只报不加**

过滤式（`record.rs:16` 的 worklog 查询，外层 `WHERE rec.xwork = $1`）：

```sql
COALESCE(NULLIF(TRIM(r.work_id), ''), NULLIF(TRIM(r.work), ''))
```

子查询会被 PostgreSQL 展平，外层谓词直接落在该表达式上（EXPLAIN 里是 `Filter: (... COALESCE(...) = 'rw-7')`），
所以**表达式索引能够匹配**。实测（一次性 PG，x_record 50 000 行）：

| 查询 | 无索引 | 有 `((expr), create_time DESC)` |
|---|--:|--:|
| 形状对拍（同结构子查询） | 17.7 ms，500 buffers | **0.29 ms**，103 buffers |
| **真实 worklog SQL**（从 worklog.rs 抽出的原文，`$1` 代入 'rw-7'） | 26.5 ms，505 buffers | **1.23 ms**，105 buffers |

```sql
CREATE INDEX idx_x_record_work_expr ON x_record
  ((COALESCE(NULLIF(TRIM(work_id), ''), NULLIF(TRIM(work), ''))), create_time DESC);
```

**为什么本轮不加**：任务第 2 条要求的是「评估可行性并实测」，而且更好的长期修法是让查询直接
`WHERE work_id = $1 OR (work_id IS NULL AND work = $1)`（可走现有 `(work_id)` / `(work_id, record_type)`），
或写入时把 `work` 归一进 `work_id` —— 两者都属改语义/改查询，超出本单。
表达式索引会为每次审计写入多维护一份表达式值，是否接受应由部署方拍板。
数字留在这里，可直接派单。

## 3. 冗余索引：部署决策（只报不删）

判据：同表、非部分、非唯一，且列序列是另一条索引的**前缀**。来自已迁移库的 `pg_indexes`。

| # | 冗余索引（表 · 列） | 被谁覆盖 | 删除影响 | 验证语句 |
|--:|---|---|---|---|
| 1 | `idx_auth_person_identity_person`（auth_person_identity · person_id） | `auth_person_identity_pkey (person_id, identity_id)` | 身份关联表的写入少维护一条索引；按 person_id 的查找/连接仍走 PK 前缀。无查询回归风险（PK 不可删）。 | `SELECT indexdef FROM pg_indexes WHERE tablename='auth_person_identity';` 然后 `EXPLAIN SELECT * FROM auth_person_identity WHERE person_id='x';` 应显示 PK |
| 2 | `idx_auth_person_role`（auth_person_role · person_id） | `auth_person_role_pkey (person_id, role_id, unit_id)` | 同上（授权写入变轻）。 | 同上，`EXPLAIN ... WHERE person_id='x'` |
| 3 | `idx_x_cms_commend_doc`（x_cms_commend · doc_id） | `idx_x_cms_commend_doc_create_time (doc_id, deleted_at, create_time)` | 点赞/评论写入少一条索引；按 doc_id 的列表仍走覆盖索引首列。 | `EXPLAIN SELECT * FROM x_cms_commend WHERE doc_id='x';` |
| 4 | `idx_x_correlation_from`（x_correlation · from_type, from_bundle） | `idx_x_correlation_from_site (from_type, from_bundle, site)` | 关联写入变轻；两列前缀查找仍可用。 | `EXPLAIN SELECT * FROM x_correlation WHERE from_type='a' AND from_bundle='b';` |
| 5 | `idx_x_record_work`（x_record · work_id） | `idx_x_record_work_id_record_type (work_id, record_type)` | 审计写入（每动作一行）少维护一条索引；按 work_id 查日志仍走覆盖索引首列。 | `EXPLAIN SELECT * FROM x_record WHERE work_id='x';` |

注意：`idx_x_task_person` **不算**冗余 —— 新的 `idx_x_task_person_create_time` 是部分索引
（`WHERE deleted_at IS NULL`），带不带该谓词的查询不能互相替代。

删除索引属部署/写放大决策，且需要回滚窗口，本轮不删。

## 4. x_org_unit：不做

`x_org_unit` 的排序/树读（`organization_assemble_control/src/lib.rs:135/143`）基本是全量树读、
表只有几百行；加排序索引对全量结果集没有收益，反而多一份写维护。只记录，不实施。

## 5. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `python scripts/check_migration_order.py` | 0 |
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| 带库应用迁移（一次性 PG 55478，已删） | 成功；`pg_indexes` 验证到 121 与 122 两条索引 |
| `field_inventory_snapshot.py --check`（surface / cms / mcp） | 0 / 0 / 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 6. 限制

- x_task 的实测收益是毫秒级绝对量；真正的价值在数据量增长后的 O(N) → O(命中行)。
- x_record 表达式索引的数字来自 5 万行合成数据；真实审计表更大，收益应更明显，但写入代价也更大。
- 冗余索引的「删除影响」是静态推理（覆盖索引首列相同），未做删除后的全量回归。
