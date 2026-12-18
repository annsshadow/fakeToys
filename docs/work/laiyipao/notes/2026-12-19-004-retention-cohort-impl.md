# 留存 cohort 实现（D1/D7 + admin 接口 + 测试）

- 日期：2026-12-18（工作树取证时间）
- 任务：t352（按设计 note [`2026-12-19-003-retention-cohort-design.md`](./2026-12-19-003-retention-cohort-design.md) 落实现）
- 范围：`laiyipao/server/`（domain / service / httpapi / routes）、本文件

## 1. 口径

- **首访日**：用户在查询窗口 `[from, to)` 内最早出现事件的 `Asia/Shanghai` 业务日
  （`MIN((occurred_at AT TIME ZONE 'Asia/Shanghai')::date)`）。与 `domain.TelemetryDay` 同一日界。
- **Dn 留存**：首访日 + n 当天有**至少一条**事件的用户数；重复事件按 `DISTINCT user_id, day` 去重。
- **分母**：该首访日的用户数（`Users`）。
- **未来 cohort**：首访日 + n 还没到（按业务日 > today）时，`D1Ready`/`D7Ready` 为 `false`、值回 0。
  「还没发生」与「留存为 0」在接口里必须可区分（`domain.RetentionDay` 负责判定，纯函数、有单测）。
- 右端开区间：handler 复用 `queryTimeRange`，`to=YYYY-MM-DD` 被解释为次日 00:00（不含）。

## 2. SQL（`internal/service/retention.go` 的 `retentionCohortSQL`）

```sql
WITH days AS (
    SELECT DISTINCT user_id,
           (occurred_at AT TIME ZONE 'Asia/Shanghai')::date AS day
      FROM client_events
     WHERE (occurred_at AT TIME ZONE 'Asia/Shanghai')::date >= $1::date
       AND (occurred_at AT TIME ZONE 'Asia/Shanghai')::date <  ($2::date + 7)
), first_seen AS (
    SELECT user_id, MIN(day) AS first_day
      FROM days
     WHERE day < $2::date
     GROUP BY user_id
)
SELECT f.first_day,
       COUNT(*) AS users,
       COUNT(*) FILTER (
           WHERE EXISTS (SELECT 1 FROM days d WHERE d.user_id = f.user_id AND d.day = f.first_day + 1)
       ) AS d1,
       COUNT(*) FILTER (
           WHERE EXISTS (SELECT 1 FROM days d WHERE d.user_id = f.user_id AND d.day = f.first_day + 7)
       ) AS d7
  FROM first_seen f
 GROUP BY f.first_day
 ORDER BY f.first_day
```

要点：

- 谓词写在**日期表达式**上，命中 00032 的表达式索引；两侧都是半开区间。
- `days` 多扫 7 天（到 `to+7`），这样 `to-1` 的 cohort 也能算 D7；`first_seen` 仍只在 `day < to` 里取 MIN，
  不会把「首访在窗口之后」的用户算成 cohort。
- 参数传 `YYYY-MM-DD` 字符串（先 `domain.TelemetryDay` 归一），避免 `timestamptz::date` 依赖会话时区。

## 3. EXPLAIN（真实 PG，5 万行合成事件）

```
EXPLAIN (ANALYZE, BUFFERS, COSTS OFF) <上面的 SQL，$1=2026-12-01, $2=2026-12-08>
```

关键行（原文节选）：

```
CTE days
  ->  HashAggregate (actual time=9.126..9.209 rows=1400 loops=1)
        ->  Bitmap Heap Scan on client_events (actual time=0.585..6.981 rows=23334 loops=1)
              Recheck Cond: ((((occurred_at AT TIME ZONE 'Asia/Shanghai'::text))::date >= '2026-12-01'::date) AND (((occurred_at AT TIME ZONE 'Asia/Shanghai'::text))::date < '2026-12-15'::date))
              ->  Bitmap Index Scan on idx_client_events_day (actual time=0.420..0.421 rows=23334 loops=1)
                    Index Cond: ((((occurred_at AT TIME ZONE 'Asia/Shanghai'::text))::date >= '2026-12-01'::date) AND (((occurred_at AT TIME ZONE 'Asia/Shanghai'::text))::date < '2026-12-15'::date))
Execution Time: 10.822 ms
```

结论：`idx_client_events_day` 被实际使用（Bitmap Index Scan + Index Cond 正是表达式谓词），
5 万行上 10.8ms。`days` 因被引用 3 次被物化（HashAggregate 去重），这是预期的。

## 4. 接口

- 路由：`GET /api/v1/admin/retention?from=YYYY-MM-DD&to=YYYY-MM-DD`（`adm` 组，`requireAdmin`；
  只读，不挂 `requireWritable`，与其它 admin GET 一致）。
- handler：`internal/httpapi/handlers_retention.go` 的 `adminRetention`。
  省略参数时默认最近 14 天；非法日期 / 反转区间经 `queryTimeRange` 返回 400。
- 响应：`[]RetentionCohortView`，字段
  `firstDay`（业务日 `YYYY-MM-DD`）、`users`、`d1`、`d7`、`d1Ready`、`d7Ready`。
- 前端 admin 页面尚未实现：路由已登记进 `KNOWN_UNSERVED`
  （`internal/httpapi/route_consumption_test.go`，带理由与本文锚点），前端接上后必须删除该豁免。

## 5. 测试

纯逻辑（`internal/domain/retention_test.go`）：

```
$ go test ./internal/domain/ -run TestRetentionDay -v
--- PASS: TestRetentionDayUsesBusinessTimeZone
--- PASS: TestRetentionDayFutureCohortIsNotReady
--- PASS: TestRetentionDayNormalizesFirstDay
```

带库（`internal/service/retention_db_test.go`，一次性 PG `postgres:16-alpine` + `TEST_DATABASE_URL`，用完删除）：

```
$ TEST_DATABASE_URL=postgres://oa4rust:password@localhost:55457/postgres go test ./internal/service/ -run TestAdminRetention -v
--- PASS: TestAdminRetentionCohortsEmpty (2.84s)
--- PASS: TestAdminRetentionCohortsDedupAndBusinessDay (2.03s)
--- PASS: TestAdminRetentionCohortsFutureCohortNotReady (1.99s)
PASS
ok  github.com/laiyipao/server/internal/service
```

覆盖：空数据（0 行、不报错）；同一用户同日重复事件只算一次且 D1 命中；UTC 16:30 归到北京次日；
D1 未活跃用户不计入；未来 cohort 的 `Ready=false` 且值 0。

httpapi（含新增路由的消费守卫）：

```
$ TEST_DATABASE_URL=postgres://oa4rust:password@localhost:55457/oa4rust go test ./internal/httpapi/ -run 'Admin|Route|Exemption' -count=1
ok  github.com/laiyipao/server/internal/httpapi  212.772s
```

## 6. 门禁

```
$ go build ./...        # exit 0
$ gofmt -l internal/ cmd/   # 无输出
$ go vet ./internal/domain/ ./internal/service/ ./internal/httpapi/   # exit 0
```

## 7. 未做 / 已知限制（如实）

- `event_cohorts` 仍是占位表：本轮是即时聚合，没有物化写入；数据量大时再考虑把结果落进该表。
- 接口无分页、未限制窗口长度（数据本身受 `client_events` 90 天保留期约束）。
- 未做 admin 前端页面（本任务范围是服务端；前端接上后删除 `KNOWN_UNSERVED` 豁免）。
