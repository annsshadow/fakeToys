# SQL 索引覆盖审计（WHERE/JOIN/ORDER BY vs 迁移索引）

- 日期：2026-12-20（工作树取证时间 2026-12-19）
- 任务：t598
- 结论：有代码证据的缺口 4 组；已实施 1 个子项（迁移 121）；冗余索引 5 条（只报不删）。

## 1. 方法（可复现）

1. 在一次性 PG 上应用全部迁移（`./target-linux/debug/oa4rust --migrate-only`），
   从 `pg_indexes` 导出**真实索引**（580 条）而不是解析迁移文本（第一版按文本解析时把 `pp_c_work.xid`
   误报成无索引，实际有 `idx_pp_c_work_xid`）：
   `psql -At -c "SELECT tablename || '|' || indexdef FROM pg_indexes WHERE schemaname='public'"`
2. 扫 `crates/*/src/**/*.rs`（排除测试）里的 SQL 字符串字面量，按语句拆出
   `WHERE` / `JOIN ... ON` / `ORDER BY` 段，解析表与别名（`FROM|JOIN|UPDATE|INTO table alias`），
   收集 `(表, 列)` 使用次数与**调用点 file:line**；只对单表语句归因裸列。
3. 对账：某 `(表, 列)` 若没有任何索引的**首列**是该列（复合索引只看前缀），记为候选缺口。
4. 人工复核每条 Top：读实际 SQL 与调用点，剔除投影/表达式/低价值项。

## 2. 有代码证据的缺口（人工复核后）

| 表.列 | 次数 | 调用点 / 证据 | 判定 |
|--:|---|---|---|
| `x_task.person` + `ORDER BY create_time DESC` | 高 | `processplatform_assemble_surface/src/task.rs:303-321`（GET `/task/list/my/paging/{page}/size/{size}`，前端「待我处理」） | **真缺口：已实施**（迁移 121） |
| `x_task.task_status` + `start_time` 范围 | 中 | `processplatform_service_processing/src/lib.rs:2413`（每小时维护扫描：`task_status='active' AND start_time < now-24h AND end_time IS NULL`） | 候选：现有仅有 `(task_status) WHERE deleted_at IS NULL` 部分索引；复合 `(task_status, start_time)` 可做范围。**未实施**（后台任务，收益需量的证据） |
| `x_record.work_id` / `work` / `create_time` | 22 / 20 / 13 | `processplatform_assemble_surface/src/record.rs:16`（worklog 列表） | **现实缺口但不宜简单加索引**：过滤条件写的是 `COALESCE(NULLIF(TRIM(r.work_id),''), NULLIF(TRIM(r.work),''))`（表达式），现有 `(work_id)` 与 `(work_id, record_type)` 都无法服务表达式；`ORDER BY create_time DESC` 也没有复合前缀。要修需改查询或加**表达式索引**，属改语义/扩面，本轮只报 |
| `x_org_unit.sort/level/name/creator/create_time` | 14–17 | `organization_assemble_control/src/lib.rs:135/143`（部门树列表） | 低价值：组织单元是小表、查询基本是全量树读；排序索引对大结果集无意义。**只报** |

被剔除的噪声（如实记）：`auth_person.auth_person`、`pp_c_work.pp_c_work` 这类「表名被当成列」的条目，
来自别名归因的粗糙（列名恰好等于表名）；`x_work.title`（read.rs:277）是 `COALESCE(w.title,'')` 的**投影**，不是谓词。

## 3. 冗余/重复索引（只报不删）

判据：同表、非部分索引、非唯一索引，且列序列是另一条索引的**前缀**。

```
auth_person_identity: idx_auth_person_identity_person(person_id) 被 auth_person_identity_pkey 覆盖
auth_person_role:     idx_auth_person_role(person_id)             被 auth_person_role_pkey 覆盖
x_cms_commend:        idx_x_cms_commend_doc(doc_id)               被 idx_x_cms_commend_doc_create_time(doc_id, deleted_at, create_time) 覆盖
x_correlation:        idx_x_correlation_from(from_type, from_bundle) 被 idx_x_correlation_from_site(..., site) 覆盖
x_record:             idx_x_record_work(work_id)                  被 idx_x_record_work_id_record_type(work_id, record_type) 覆盖
```

删除索引属产品/部署改动（写放大、回滚代价），本轮不做。

## 4. 实施的子项：迁移 121

`migrations/121_x_task_person_create_time_index.sql`（+ `_rollback.sql`）：

```sql
CREATE INDEX IF NOT EXISTS idx_x_task_person_create_time
  ON x_task (person, create_time DESC) WHERE deleted_at IS NULL;
```

不改任何查询语义，只加索引。

### 实测（一次性 PG，20 000 行 / 200 人，`EXPLAIN (ANALYZE, BUFFERS, COSTS OFF)`，同一查询）

加索引前（现有 `idx_x_task_person`）：

```
Limit (actual time=0.153..0.155 rows=20)
  ->  Sort (Sort Key: create_time DESC, top-N heapsort)
        ->  Bitmap Heap Scan on x_task t (rows=100)
              ->  Bitmap Index Scan on idx_x_task_person
Buffers: shared hit=102
Execution Time: 0.199 ms
```

加索引后：

```
Limit (actual time=0.036..0.057 rows=20)
  ->  Index Scan using idx_x_task_person_create_time on x_task t (rows=20)
        Index Cond: (person = 'person-7')
        Filter: (task_status = ANY (...))
Buffers: shared hit=20 read=2
Execution Time: 0.083 ms
```

**Sort 节点消失**，缓冲从 102 降到 22。行数或单人待办越多，收益越大。

## 5. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `python scripts/check_migration_order.py` | 0：`正向 123 / 回滚 108（配对 108，仅正向 15，仅回滚 0）；正向重号 4 组（allowlist 4 组）` |
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| 带库应用迁移（一次性 PG 55477，已删） | 迁移成功，`pg_indexes` 中可见 `CREATE INDEX idx_x_task_person_create_time ON public.x_task USING btree (person, create_time DESC) WHERE (deleted_at IS NULL)` |
| `field_inventory_snapshot.py --check`（surface / cms / mcp） | 0 / 0 / 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 6. 限制

- 缺索引清单来自静态 SQL 文本 + 真实索引定义；表达式谓词（如 `COALESCE(...)`）与动态 SQL 会限制归因，
  因此只报告了人工复核过的条目。
- `(task_status, start_time)` 只是一个候选：维护扫描还要 join x_work，是否值得建需要更大数据量的实测。
- 没有删除任何冗余索引（属产品/部署决策）。
