# 留存 cohort 计算路径（t351 attempt 3）：核验与实跑验证

- 日期：2026-12-19
- 任务：t351（attempt 3；依据 benchmark 最推荐项 1「留存 cohort 真算出来」）
- 范围：只读核验 + 一次性 PG 实跑；本文件。未改任何生产代码，未改其它子项目，未动 git。

## 1. 结论：t351 目标已由 t352 完整满足，本轮无代码缺口

t351 的三块目标（D1/D7 计算、admin 接口、测试）已由 t352 实现并落地（见
[`2026-12-19-004-retention-cohort-impl.md`](./2026-12-19-004-retention-cohort-impl.md)），
后续 [`2026-12-19-006-retention-admin-page.md`](./2026-12-19-006-retention-admin-page.md)
补了 admin 前端页、[`2026-12-19-009-retention-window-guard.md`](./2026-12-19-009-retention-window-guard.md)
补了窗口上限守卫。本轮按 captain 指引核验当前工作树，确认无实质缺口，故不凑数改代码；
本轮的独立价值是**用一次性 PG 实跑了比 t352 note 004 更完整的测试矩阵**（含窗口守卫 3 条与 httpapi 接口层），
给出可复核的 passed/failed/skipped 与退出码。

| t351 目标 | 工作树落点 | 本轮核验 |
|---|---|---|
| 表结构 / 事件上报入口 / 已有查询接口 | `00032_telemetry_events.sql` 建 `client_events` 与表达式索引 `idx_client_events_day`；`event_cohorts` 仍占位 | ✅ 只读确认 |
| 按首访日分 cohort 算 D1/D7、日期区间查询 | `internal/domain/retention.go`、`internal/service/retention.go` 的 `retentionCohortSQL` | ✅ 代码 + SQL + 实跑 |
| admin 鉴权接口 | `GET /api/v1/admin/retention`（`adm` 组 `requireAdmin`），`handlers_retention.go` | ✅ httpapi 实跑 |
| 可走索引的 SQL（避免全表扫） | 日期表达式谓词命中 `idx_client_events_day`，t352 note 004 §3 有 EXPLAIN 证据 | ✅ 复核（本轮未重跑 EXPLAIN） |
| 测试（空数据 / 跨天时区 / 重复事件去重） | `retention_test.go`、`retention_db_test.go`、`handlers_retention_test.go` | ✅ 全部实跑通过 |

口径与 SQL 原文见 t352 note 004 §1-2，本轮不重复。要点：首访日取 `Asia/Shanghai` 业务日的
`MIN((occurred_at AT TIME ZONE 'Asia/Shanghai')::date)`；Dn=首访日+n 当天有事件的用户数，
`DISTINCT user_id, day` 去重；未来 cohort `Ready=false` 且值 0（可区分「未发生」与「留存为 0」）。

## 2. 本轮实跑验证（一次性 PG `postgres:16-alpine`，容器 `lyp-t351-pg` 端口 55457，用完即删）

环境：Go 1.26.3 windows/amd64；`migrations/` 42 个文件；测试经 `internal/testutil/scratchdb`
用 `TEST_DATABASE_URL` 推导管理库 DSN 自建 scratch 库 + `db.Migrate` + `seeder.Run`。

### 2.1 门禁

```
$ go build ./...                       # BUILD_EXIT=0
$ gofmt -l internal/ cmd/              # 无输出，GOFMT_EXIT=0
```

### 2.2 纯逻辑（domain，不需 PG）

```
$ go test ./internal/domain/ -run TestRetentionDay -v -count=1
--- PASS: TestRetentionDayUsesBusinessTimeZone
--- PASS: TestRetentionDayFutureCohortIsNotReady
--- PASS: TestRetentionDayNormalizesFirstDay
PASS  ok  github.com/laiyipao/server/internal/domain  0.032s
DOMAIN_TEST_EXIT=0     passed=3 failed=0 skipped=0
```

### 2.3 带库（service retention，TEST_DATABASE_URL 指向一次性 PG）

```
$ TEST_DATABASE_URL=postgres://postgres:password@127.0.0.1:55457/postgres?sslmode=disable \
    go test ./internal/service/ -run TestAdminRetention -v -count=1
--- PASS: TestAdminRetentionCohortsEmpty (2.51s)
--- PASS: TestAdminRetentionCohortsDedupAndBusinessDay (2.09s)
--- PASS: TestAdminRetentionCohortsFutureCohortNotReady (2.05s)
--- PASS: TestAdminRetentionCohortsRejectsInvertedWindow (2.00s)      # note 009 窗口守卫
--- PASS: TestAdminRetentionCohortsRejectsOversizedWindow (2.00s)    # note 009 窗口守卫
--- PASS: TestAdminRetentionCohortsAcceptsMaxWindow (2.00s)          # note 009 窗口守卫
PASS  ok  github.com/laiyipao/server/internal/service  14.747s
SERVICE_TEST_EXIT=0     passed=6 failed=0 skipped=0
```

覆盖：空数据 0 行不报错；同用户同日重复事件只算 1 且 D1 命中；UTC 16:30 归北京次日；
未来 cohort `Ready=false` 且值 0；反转区间 / 超窗口被拒、最大窗口被接受。

### 2.4 接口层（httpapi，admin 鉴权 + 窗口守卫）

```
$ TEST_DATABASE_URL=... go test ./internal/httpapi/ -run TestAdminRetentionWindowGuard -v -count=1
GET /api/v1/admin/retention?from=2000-01-01&to=2001-01-01 -> 400
GET /api/v1/admin/retention?from=2026-01-02&to=2026-01-01 -> 400
--- PASS: TestAdminRetentionWindowGuard (2.16s)
PASS  ok  github.com/laiyipao/server/internal/httpapi  2.200s
HTTPAPI_TEST_EXIT=0     passed=1 failed=0 skipped=0
```

容器 `docker rm -f lyp-t351-pg` → RM_EXIT=0，无残留。

## 3. 报告口径（如实）

- **由 t352 满足**：D1/D7 计算与 SQL、admin 接口、边界测试（空数据/跨天时区/去重/未来 cohort），
  以及后续 note 006 前端页、note 009 窗口守卫。本轮只读核验确认齐备，未改生产代码。
- **本轮补齐**：无代码缺口可补；新增本 note，记录一次性 PG 实跑的完整测试矩阵。
  相对 t352 note 004，本轮新增实测证据是 service 窗口守卫 3 条 + httpapi 接口层 1 条（此前 note 004 只记了 service 3 条 + httpapi 正则批次）。
- **未验证 / 已知限制**：
  - 本轮**未重跑 EXPLAIN**（索引证据沿用 t352 note 004 §3，未对新数据重测）。
  - 未跑 `go test ./...` 全包（t410 曾记录全包有既有测试间干扰导致的 flaky FAIL，与本路径无关）；本轮只跑定向测试。
  - `event_cohorts` 仍是占位表，本实现为即时聚合、无物化写入；接口无分页（数据受 `client_events` 90 天保留期约束）——沿用 t352 note 004 §7，未改变。
