# 迁移逃生通道判据：何时用 NO TRANSACTION + CONCURRENTLY + lock_timeout

- 日期：2026-12-19
- 来源：`docs/work/cross/audits/2026-12-19-001-evolution-roadmap-round2.md` P2-5（缺口 2）
- 适用项目：laiyipao 服务端（`laiyipao/server/migrations/`，goose）
- 结论先行：**默认保持在事务里**。只有「表 ≥ 100 万行且处写主路径」的建索引迁移，才退出事务并改用 `CONCURRENTLY` + `lock_timeout`。

## 1. 本仓库现状

| 事实 | 证据 |
|---|---|
| 迁移由 goose 在**单事务**里逐条执行（除非迁移文件显式声明 NO TRANSACTION） | `laiyipao/server/internal/store/store.go:264` `goose.NewProvider(goose.DialectPostgres, sqlDB, fsys, goose.WithSessionLocker(locker))` |
| 迁移专用池**显式关掉**了两道超时：`statement_timeout=0`、`lock_timeout=0` | `laiyipao/server/internal/store/store.go:315-316` |
| 迁移必须独占一条会话锁连接，因此池至少 2 条连接 | `laiyipao/server/internal/store/store.go:246-248`、`:258-261` |

后果：普通的 `CREATE INDEX` 是**非** CONCURRENTLY 的，它持 `SHARE` 锁直到事务结束 —— `SELECT` 不受影响，但 `INSERT/UPDATE/DELETE` 全部排队等它。因为迁移会话的 `lock_timeout=0`，一旦排在一条长事务后面，迁移会**无限等锁**，期间新写入也在排队。这正是「要不要退出事务」这个问题存在的原因。

## 2. 逃生通道怎么写（每一句都有出处）

```sql
-- +goose NO TRANSACTION
-- +goose Up
-- 先设等锁上限：迁移池的 lock_timeout 是 0（见 §1），不设就是无限等。
SET lock_timeout = '3s';
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_example ON some_table (some_col);
RESET lock_timeout;

-- +goose Down
DROP INDEX CONCURRENTLY IF EXISTS idx_example;
```

| 要点 | 出处 |
|---|---|
| `NO TRANSACTION` 注解存在，写法是 `-- +goose NO TRANSACTION` | goose 官方文档 · https://pressly.github.io/goose/reference/annotations/ |
| 注解**大小写敏感**（写成 `No Transaction` 不生效） | goose issue #765 · https://github.com/pressly/goose/issues/765 |
| **即使退出事务，CONCURRENTLY 仍有失败坑**（NoTx 下失败/重试行为不完美，issue 至今 open） | goose issue #794 · https://github.com/pressly/goose/issues/794 |
| `CREATE INDEX CONCURRENTLY` **不能**在事务块里执行 | goose issue #292 · https://github.com/pressly/goose/issues/292；PostgreSQL 文档 · https://www.postgresql.org/docs/current/sql-createindex.html |
| CONCURRENTLY 失败会留下 **INVALID 索引**，必须 `DROP INDEX` 后重试（不是自动清理） | 同上 PostgreSQL `CREATE INDEX` 文档（CONCURRENTLY 一节） |
| `lock_timeout` 的语义：只计「等锁」时间，超时报 `55P03` | PostgreSQL 文档 · https://www.postgresql.org/docs/current/runtime-config-client.html#GUC-LOCK-TIMEOUT |

⚠️ 不要只看到「有这个逃生通道」就用它：`NO TRANSACTION` 换来的是非阻塞，代价是**失去整篇迁移的原子性**（见 §4）。

## 3. 判据：什么时候用

**门槛（可判定）**：下面两条**同时**成立才用逃生通道：

1. `pg_class.reltuples`（或 `SELECT count(*)`）显示表 **≥ 1,000,000 行**；
2. 该表在**写主路径**上 —— 任何玩家/运营写请求会拿它的行锁（例如 `battle_records`、`wallet_flows`、`admin_idempotency_keys` 这类每笔请求都写的表）。

**1,000,000 的依据（估算，不是实测）**：

- btree 构建大致线性。按现代硬件每行约 1–3 µs 估算：100 万行 ≈ 1–3 s，10 万行 ≈ 0.1–0.3 s。
- 本仓库的运行期等锁上限是 `DB_ACQUIRE_TIMEOUT` 默认 5 s（见 `laiyipao/server/internal/config/config.go` 的字段注释），客户端典型超时 10 s。100 万行的构建时间已经逼近 5 s，阻塞期间写请求会开始超时/503；10 万行则留有 10 倍以上余量，普通 `CREATE INDEX` 可以接受。
- ⚠️ 诚实标注：`00040` 注释里的「5 万行」实测是**扫描**耗时（Seq Scan 3.66ms → Index Scan 0.29ms），**不是**建索引耗时，不能拿来当门槛依据。上面的每行成本是估算，第一次真正用逃生通道时应把实测构建时间回填到本文。

**不满足门槛时**：保持在默认事务里（可回滚，§4）。表大但**不在**写主路径上（纯读的归档表、日志表）也可以留在事务里。

**行数估不准时**：`SELECT reltuples::bigint FROM pg_class WHERE relname = '<table>'`；ANALYZE 过的库够用。判不准就按「满足」处理（更安全的一侧）。

## 4. 反例：全仓都给迁移加 NO TRANSACTION 会失去什么

- **失败不再自动回滚**。本仓库的迁移不只有建索引，还有回填、`ALTER`、种子数据；退出事务后中途失败会留下半成品（索引在建、列已加、数据改了一半），重跑时撞「已存在」。
- **goose 版本表与实际状态可能不一致**：迁移失败 → 版本不记录，但已经执行的语句留在库里；下一次部署会重新执行整篇。
- **不再有原子 DDL**：`CREATE INDEX` 与随后的 `ALTER TABLE`/数据修正不能同生共死。
- **并发索引本身也会失败**：INVALID 索引需要人工 DROP 重试（§2）。

所以口径是：**默认事务；逃生通道只给「确实会锁写超过可接受时长」的建索引迁移**，并在迁移文件里写清用了它的理由。

## 5. 当前是否需要（本轮结论）

不需要。现有迁移里的索引都是普通 `CREATE INDEX`（`00034`、`00035`、`00040` 等），本轮普查没有发现任何表接近 §3 的门槛（行数以 `pg_class.reltuples` 为准，判断命令已写在 §3）。因此本轮**没有给任何迁移加 NO TRANSACTION 或 CONCURRENTLY**，只补了 `00040` 的说明并写下这份判据。

## 6. 参考

- goose 注解文档：https://pressly.github.io/goose/reference/annotations/
- goose #292（CONCURRENTLY in transaction）：https://github.com/pressly/goose/issues/292
- goose #765（NO TRANSACTION 大小写敏感）：https://github.com/pressly/goose/issues/765
- goose #794（CONCURRENTLY + NoTx 仍失败，open）：https://github.com/pressly/goose/issues/794
- PostgreSQL `CREATE INDEX`：https://www.postgresql.org/docs/current/sql-createindex.html
- PostgreSQL `lock_timeout`：https://www.postgresql.org/docs/current/runtime-config-client.html#GUC-LOCK-TIMEOUT
