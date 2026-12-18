# 留存 cohort：设计取证与未完成项

- 日期：2026-12-19
- 任务：t351（本轮 attempt 2 未完成实现，只留下取证与设计，供下一轮直接派单）

## 1. 取证（event_cohorts 是占位表）

`Select-String 'event_cohorts|cohort'` 在 `laiyipao/server` 的命中只有四处：

- `migrations/00032_telemetry_events.sql:41`：建表 `event_cohorts (first_day DATE, user_bucket TEXT DEFAULT '', users BIGINT, d1 BIGINT, d7 BIGINT, d30 BIGINT, PRIMARY KEY (first_day, user_bucket))`；
- `migrations/00032_telemetry_events.sql:51`：表注释「首访队列 D1/D7/D30 留存」；
- `migrations/00032_telemetry_events.sql:55`：Down 段 DROP；
- `internal/store/telemetry_migration_test.go:40`：只断言表存在。

**结论**：没有写入方、没有读取方、没有接口。它是占位表，不是「已有计算路径」。

## 2. 口径（建议）

- 首访日 = 该 user 在查询窗口内 `MIN((occurred_at AT TIME ZONE 'Asia/Shanghai')::date)`；与 `domain.TelemetryDay` 同一日界。
- Dn 留存 = 首访日 + n 当天有**至少一条**事件的用户数（重复事件按用户去重）。
- 分母 = 该首访日的用户数；只对「首访日 + n 已过去」的 cohort 报 Dn（未来的 cohort 记 0 或不展示，需在接口里写清）。

## 3. SQL 草案（可走现有索引）

现有索引（00032:19-24）：`(user_id, occurred_at DESC)`、`(event, occurred_at DESC)`、`CAST(occurred_at AT TIME ZONE 'Asia/Shanghai' AS date)`。

```sql
WITH first_seen AS (
  SELECT user_id, MIN((occurred_at AT TIME ZONE 'Asia/Shanghai')::date) AS first_day
    FROM client_events
   WHERE occurred_at >= $1 AND occurred_at < $2
   GROUP BY user_id
), active AS (
  SELECT DISTINCT user_id, (occurred_at AT TIME ZONE 'Asia/Shanghai')::date AS day
    FROM client_events
   WHERE occurred_at >= $1 AND occurred_at < $2
)
SELECT f.first_day, COUNT(*) AS users,
       COUNT(*) FILTER (WHERE EXISTS (SELECT 1 FROM active a WHERE a.user_id = f.user_id AND a.day = f.first_day + 1)) AS d1,
       COUNT(*) FILTER (WHERE EXISTS (SELECT 1 FROM active a WHERE a.user_id = f.user_id AND a.day = f.first_day + 7)) AS d7
  FROM first_seen f
 GROUP BY f.first_day ORDER BY f.first_day;
```

- 窗口条件 `occurred_at >= $1 AND occurred_at < $2` 是刻意的：表达式索引 `CAST(occurred_at AT TIME ZONE ... AS date)` 只能服务等值/范围在**表达式**上的谓词，直接给 `occurred_at` 范围可走 `idx_client_events_user_occurred` 的前缀之外的部分；大表上应实测 `EXPLAIN` 再定。
- `DISTINCT` 处理重复事件；跨天边界由 `AT TIME ZONE 'Asia/Shanghai'` 决定（UTC 16:00 = 北京次日 00:00）。
- 数据量大时 `active` 物化代价高，可改成按 cohort 逐日 `EXISTS`（每个首访日一条）或物化到 `event_cohorts`（表已经在了）。

## 4. 接口与测试（待做）

- 路由：`adm.Get("/retention", ...)`（admin 鉴权组，`routes.go` 的管理端段）。
- handler → `Service.AdminRetentionCohorts(ctx, from, to)`。
- 测试：空数据（全 0 行）、同一用户重复事件只算一次、跨天时区（UTC 16:30 算次日）、首访日 + 1 无事件的用户 D1=0。
- 带库测试用一次性 PG（`TEST_DATABASE_URL`）。

## 5. 未完成项（如实）

- 本轮没有写任何 Go 代码、没有迁移、没有接口、没有测试。
- 原因：本轮可用的执行预算已耗尽；宁可不交半成品代码，也不交编译不过的东西。
- 建议：下一轮直接按 §2–§4 派单；先实测 §3 的 `EXPLAIN`，再决定是否物化进 `event_cohorts`。
