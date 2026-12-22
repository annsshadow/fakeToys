# x_task(person, create_time) 索引实测与决策（t598 遗留）（t629）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 结论：**不新增迁移**。该索引**已经存在**（迁移 121），本单的实测也显示再建一份没有任何收益。

## 1. 源码里的真实查询

| 调用点 | SQL |
|---|---|
| `oa4rust/backend/crates/processplatform_assemble_surface/src/task.rs:319`（`task_list_my_paging_page_size_size_core`） | `... FROM x_task t WHERE t.deleted_at IS NULL AND t.task_status IN ('active','pending','processing') AND t.person = $3 ORDER BY t.create_time DESC LIMIT $1 OFFSET $2` |
| 同函数 `:330-335` | `SELECT COUNT(*) FROM x_task t WHERE` 同一谓词（无 ORDER BY） |

## 2. 现有索引（前提已过时）

```
idx_x_task_person_create_time | CREATE INDEX idx_x_task_person_create_time ON public.x_task USING btree (person, create_time DESC) WHERE (deleted_at IS NULL)
```

定义在 `oa4rust/backend/migrations/121_x_task_person_create_time_index.sql:17`，回滚在 `121_x_task_person_create_time_index_rollback.sql:3`。该迁移的头注释也记录了加索引前后的 EXPLAIN 对比。⇒ t598 留下的这一组**已经被迁移 121 收口**。

## 3. 独立复测（一次性 PG16 + 全量迁移 + x_task 3 万行）

方法：`max_parallel_workers_per_gather=0`，`EXPLAIN (ANALYZE, BUFFERS)`，每档 6 轮取中位数；数据两种分布（偏斜：单用户 24k；均匀：400 人）；对比「现状（已有 121 索引）」与「再建一份重复的 (person, create_time) 索引」。

| 分布 | 现状 median / buffers | 再加一份重复索引 | 加速比 |
|---|---|---|---|
| 偏斜（单用户 24k） | 0.068 ms / 3 | 0.065 ms / 3 | **1.05×** |
| 均匀（400 人） | 0.050 ms / 2 | 0.053 ms / 2 | **0.93×** |

判据（≥2 倍稳定收益）不满足 ⇒ 不建。

> 与 captain 转述的旁证（偏斜 7.51×、buffers 725→20）的差异：那份旁证测的是「没有 121 索引」的情况；本机跑的是**全部迁移**后的库，121 索引已在，所以我的「无索引」臂其实一直走索引（buffers 只有 3）。两份证据不矛盾，只是基线不同。

## 4. 冗余索引核对（顺带）

- 现状同时有 `idx_x_task_person (person)` 与 `idx_x_task_person_create_time (person, create_time DESC) WHERE deleted_at IS NULL`。后者以 person 为前导列，可以服务所有 `WHERE person = ...` 的等值查询（只是不带 deleted_at 条件的查询也能用，只是少了部分索引的过滤优势）。
- 因此 `idx_x_task_person` 是**明确的冗余候选**。但任务要求删前确认无查询依赖并有 `pg_stat` 证据；全新库没有统计，现网统计也需在服务器上读。本轮只登记候选，不建删除迁移：
  ```sql
  SELECT indexrelname, idx_scan FROM pg_stat_user_indexes WHERE relname='x_task';
  ```
  若 `idx_x_task_person` 的 `idx_scan` 远低于复合索引且不存在依赖它的查询计划，再单独出删除迁移。

## 5. 门禁

| 命令 | 退出码 | 说明 |
|---|---|---|
| `cargo check --workspace --all-targets` / `fmt --check` | SKIP | 本单零 Rust 改动 |
| 迁移往返 | SKIP | 不新增迁移（121 已有 up/down） |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

一次性 PG 容器已删除。
