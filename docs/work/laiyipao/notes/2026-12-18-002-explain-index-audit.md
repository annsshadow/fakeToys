# laiyipao 服务端 EXPLAIN 索引审计（2026-12-18）

一次性 PG（回环端口 55xx，口令 `scratch`）+ `cmd/migrate` + `cmd/seed`，
再分两段 SQL 放大并 `ANALYZE`：

- 第一段：users +3000、battle_records 30000、replay_verifications 20000、
  admin_audit_logs 20000、client_events 30000、wallet_flows 30000、
  level_stars 3000、mailboxes 3000、orders 3000、battle_tokens 10000、
  settle_recomputes 5000、defenses 1000、defense_challenges 5000、
  redeem_usages 900、user_tasks 3000。
- 第二段：users 23000、battle_records 530000、replay_verifications 120000、
  client_events 230000、wallet_flows 230000。

对 22 条代表性查询跑 `EXPLAIN (ANALYZE, BUFFERS)`：用户 / 战报 / 审计 /
经济 / 验真 / 重算 / 防线 / 邮件 / 订单 / 教练 / 效率 / 兑换 / 榜单 /
我的名次 / 埋点去重。

## 唯一实测可改善项（本轮已修）

| 查询位置 | 改前 | 改后 | 处置 |
|---|---|---|---|
| `internal/service/idempotency.go` RunIdempotent 的过期清理子查询 | `Seq Scan on admin_idempotency_keys`，Execution Time 3.659ms（5 万行全未过期） | `Index Scan using idx_admin_idempotency_created`，0.290ms | 迁移 `00040_admin_idempotency_created_index.sql` |

为什么值得修：这条子查询在每次带 `Idempotency-Key` 的写请求里、**业务事务内**
执行（玩家商城购买此时正持着钱包行锁），清理每轮只删 100 行，积压时无法自愈；
稳态下几乎没有过期行，最坏情况（扫完整表删 0 行）恰是常态。

## 检查过但判定不需要改（附实测数字）

- 看板 users 聚合：多聚合同查，索引无法服务。
- 14 天 DAU：既有 `idx_battle_records_created` 已是 `(created_at, user_id)`，
  381–462ms 是规划器选了 bitmap heap scan；强制 index-only 186ms，但没有可
  发布的写法能稳定做到（单趟 `GROUP BY` 266ms、`DISTINCT` 子查询 232ms），
  且是 30s 缓存的管理端聚合 → 不改。
- 验真全表聚合 34ms、`onlyMismatched` COUNT 75ms、战斗效率 30 天日桶
  99–113ms、经济页 `wallet_flows` 聚合 44ms（`INCLUDE` 覆盖索引实测反而更慢
  101ms）、钱包对账 74ms（对账本就全扫）。
- 榜单 power/stage 2.6/7.1ms（`Index Only Scan Backward using
  idx_user_progress_power/stage`）；我的名次（R131 已走直方图 + 索引范围计数）。
- 玩家战报历史/详情/复现、邮件、订单、防线挑战、兑换记录、审计日志、战报
  列表：0.05–0.25ms，全部命中索引。
- 埋点 DAU 去重子查询 0.4–0.6ms（命中 `idx_client_events_day` 与
  `idx_client_events_user_occurred`）。
- users 昵称子串搜索：23k 行 4ms Seq Scan；btree 服务不了子串，`pg_trgm`
  是新扩展依赖 → 不改。

## 复现

```bash
# 一次性库（示例端口，口令为占位值）
docker run -d --name lyp-explain-pg -e POSTGRES_PASSWORD=scratch -p 55xxx:5432 postgres:16
export TEST_DATABASE_URL='postgres://postgres:scratch@127.0.0.1:55xxx/postgres?sslmode=disable'
cd laiyipao/server && go run ./cmd/migrate && go run ./cmd/seed
```

`internal/service/admin_idempotency_created_index_test.go` 把本轮唯一的修法
固化成可证伪用例：移走迁移 00040 时 EXPLAIN 立刻出现 `Seq Scan on
admin_idempotency_keys` 并红。
