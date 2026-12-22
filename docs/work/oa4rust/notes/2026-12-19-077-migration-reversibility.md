# 迁移可逆性验证：121/122 往返幂等 + 15 条仅正向迁移的回退影响分类

- 日期：2026-12-20（工作树取证时间 2026-12-19）
- 任务：t606
- 结论：**121/122 可逆且幂等（往返后 582 条索引定义逐字一致）**；
  `--rollback-to` 的实际下界是最近一条「有 rollback 文件」的迁移，实测退到 107 即被拒绝。

## 1. 方法（一次性 PG 55479，用完已删）

1. `oa4rust --migrate-only`（`MIGRATIONS_DIR` 指向工作树）：124 条正向迁移全部应用；
2. 快照：`SELECT c.oid || '|' || c.relname || '|' || pg_get_indexdef(c.oid) FROM pg_class c ... WHERE relkind='i'`（582 条）；
3. 再跑一次 `--migrate-only`，并**直接重放** 121/122 的 SQL 文件（绕过版本账，专门验证 `CREATE INDEX IF NOT EXISTS`）；
4. `oa4rust --rollback-to 120 --apply`：按运行器逆序执行 122、121 的 `*_rollback.sql`，并删除 `schema_migrations` 对应行；
5. 再次 `--migrate-only`，重新快照并比对。

## 2. 往返幂等结果

| 检查 | 结果 |
|---|---|
| 回滚输出 | `rollback applied: target 120_add_core_foreign_keys.sql, 2 migration(s) rolled back`（先 `122_..._rollback.sql`、再 `121_..._rollback.sql`） |
| 回滚后两条索引 | 0 条（都被删除） |
| 回滚后 `schema_migrations` 顶端 | `120_add_core_foreign_keys.sql`（121/122 行已删） |
| 再次正向应用后索引定义 | **582 条与首次完全一致**（逐行比较，`definitions_identical=True`） |
| 索引 oid | 首次 19673/19674 → 往返后 19686/19687（对象被删后重建，oid 必然变化；定义不变） |

## 3. `CREATE INDEX IF NOT EXISTS` 在重复应用时的行为

直接重放 121/122 的 SQL 文件（不经版本账）：

```
NOTICE:  relation "idx_x_task_person_create_time" already exists, skipping
NOTICE:  relation "idx_x_task_task_status_start_time" already exists, skipping
```

重放前后 oid 均为 `19673` / `19674` ⇒ **真的是 no-op**，不会重建、不会改定义。

## 4. rollback 文件正确性

121/122 的 rollback 删的正是各自建的索引（回滚后两条索引 0 条、再次应用后定义与首次一致）。
**没有发现回滚错索引的情况，未修改任何 rollback 文件。**

## 5. 15 条仅正向迁移的回退影响分类

判据：库里没有对应 `*_rollback.sql`，因此 `--rollback-to` 规划会**拒绝**回退（见 §6）。
下表按 SQL 实际内容分类（`migrations/` 下同名文件）。

| 迁移 | 类型 | 能否安全回退 | 理由 / 补偿手段 |
|---|---|---|---|
| 001_create_auth_tables | 建表（账号/角色/单位基础） | 仅空库可 DROP | 有数据时 `DROP TABLE` 丢全部账号；补偿=整库备份恢复 |
| 002_seed_auth_data | 种子数据 | **不可** | 删除会丢初始账号/角色/单位；补偿=重跑种子（会覆盖）或备份 |
| 005_org_tables | 建表 + 加列 | 增量列可不回退；建表见 001 | 旧代码不读新列即可；DROP 会丢数据 |
| 006_meeting_tables | 建表 | 仅空库可 DROP | 同 001 |
| 006_org_updated_at | `ALTER TABLE ... ADD COLUMN IF NOT EXISTS` | **可不回退**（增量） | 旧代码忽略即可；硬回退需 DROP COLUMN 丢该列数据 |
| 007_admin_seed | 管理员角色绑定种子 | **不可** | 删除后无人是 admin（全站 403）；补偿=手工重建 `auth_person_role` 绑定 |
| 007_bbs_tables | 建表 | 仅空库可 DROP | 同 001 |
| 007_secret_config | 建表（初始化密钥） | **不可** | 回退会丢初始化密钥、破坏登录；补偿=整库备份 |
| 008_file_tables | 建表 | 仅空库可 DROP | 同 001 |
| 015_create_x_custom | 建表（签名图） | 仅空库可 DROP | 同 001 |
| 016_create_x_empower | 建表（授权委托） | 仅空库可 DROP | 同 001 |
| 021_fix_bbs_table_names | `RENAME` 旧表 + 建新表 | **不可自动回退** | 反向需要 rename 映射且数据已写到新名；补偿=人工映射 |
| 038_add_program_agent_app_meta | `ALTER ... ADD COLUMN` | **可不回退**（增量） | 同 006_org_updated_at |
| 049_add_x_console_metric_xname | `ALTER ... ADD COLUMN` | **可不回退**（增量） | 同上 |
| 107_add_bbs_section_icon | `ALTER ... ADD COLUMN` | **可不回退**（增量） | 同上 |

概括：**建表/种子类不可逆（需备份恢复），加列类可以「不回退」；没有一条是危险的破坏性 DML。**

## 6. 回滚运行器的硬边界（实测）

`--rollback-to 106`（dry-run）被拒绝，原文：

```
Error: failed to roll back database migrations
Caused by:
    refusing to roll back: missing *_rollback.sql for 107_add_bbs_section_icon_rollback.sql
    (every rolled-back migration must be reversible)
```

即：部署回退只能退到最近一条「有 rollback 文件」的迁移之上；更深的回退必须手工（或先补齐 15 条 rollback）。

## 7. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `python scripts/check_migration_order.py` | 0 |
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `field_inventory_snapshot.py --check`（surface / cms / mcp） | 0 / 0 / 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 8. 限制

- 往返实验只针对 121/122（其余有 rollback 的迁移未逐条往返）。
- 15 条的分类基于 SQL 语义与运行器行为，没有真的对生产数据执行回滚（必然丢数据的事只做静态判定）。
