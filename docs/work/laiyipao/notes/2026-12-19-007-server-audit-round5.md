# laiyipao 服务端第五轮审计：留存 cohort 新代码 + 上一轮面复查（只读）

- 日期：2026-12-19（任务指定文件名日期；工作树取证时间 2026-12-18）
- 任务：t361（attempt 2）。方式：只读，未改任何产品代码；`文件:行号` 以写作时工作树为准。
- 范围：`laiyipao/server/`（本轮重点是 t352 新落地的留存 cohort），复看第四轮 C1–C7 面。
- **结论先行：没有新的、高置信、可证伪、值得派单的缺陷。** 第四轮 C1–C7 均已在主分支修复；
  留存 cohort 新代码的口径、SQL、鉴权、测试均成立。仅记录 1 条低严重度「需产品确认的口径措辞差」
  （非确定缺陷，**不建议派单**）。按「宁缺毋滥」，本轮如实写「无新缺陷」。

---

## §1 本轮审计面与逐项结论

### 1) 留存 cohort（t352 新增，`bf879b571`）

- `internal/service/retention.go:44-67` 的 `retentionCohortSQL`：
  - `days` CTE 用 `SELECT DISTINCT user_id, (occurred_at AT TIME ZONE 'Asia/Shanghai')::date`，
    谓词直接写在日期表达式上，命中 00032 的表达式索引 `idx_client_events_day`（EXPLAIN 见
    [`2026-12-19-004-retention-cohort-impl.md`](./2026-12-19-004-retention-cohort-impl.md) §3）。
  - `days` 扫 `[from, to+7)`，`first_seen` 只在 `day < to` 取 `MIN(day)`。逐项核对边界：
    `first_day ≥ from` ⇒ `first_day+1` 落在 CTE 内；`first_day ≤ to-1` ⇒ `first_day+7 ≤ to+6 < to+7`
    也落在 CTE 内。**+7 的天数覆盖正确，无 off-by-one**。
  - `DISTINCT user_id, day` + `EXISTS` 保证同一用户同一天只计一次、每个用户只归一个 cohort。无重复计数。
- `internal/service/retention.go:72-113` 的 `AdminRetentionCohorts`：
  - `fromDay/toDay` 先经 `domain.TelemetryDay` 归一成业务日字符串再传 SQL（:73-74），不依赖会话时区。
  - `now := time.Now()`（:82）虽取本机时间，但 `domain.RetentionDay` 内部用 `TelemetryDay(today)`
    归一到 Asia/Shanghai，所以 Ready 判定与服务器时区无关。
  - `rows.Err()` 有检查（:109-111），扫描错误/查询错误都包了上下文。无静默吞错。
- `internal/httpapi/handlers_retention.go:18-37` 的 `adminRetention`：复用 `queryTimeRange`，
  非法日期/反转区间 400；省略时默认 `from=today-13, to=today+1`（右端开区间含今天）。
- `internal/httpapi/routes.go:342` `adm := v1.Group("/admin", requireAdmin(s.Svc))`、`:350`
  `adm.Get("/retention", s.adminRetention)`：挂在 requireAdmin 下、与其它 admin GET 一致（只读，不挂 requireWritable）。鉴权正常。
- 结论：**留存新代码无确定性缺陷**。

### 2) 上一轮 C1–C7 修复面复查（未重复报）

- 结合 git 历史：`5dfe3f49d`（C1 锁序）、`777218a2c`（C4）、`cd538ae93`（C5/C6 相关）、
  `fe1b256f6`（C5/C6/C7）、`da1671078`（int4 溢出）、`bf879b571`（留存）等提交已在主分支。
- 抽查未发现回退或新的同类点；死循环/反向锁序/int4 截断/rows.Err 遗漏等本轮无新增。

### 3) 其它已核路径（均为「已修/非缺陷」，列此以免下一轮重复挖）

- `queryTimeRange` 大范围 DoS：受 `client_events` 90 天明细保留期约束
  （`domain/telemetry.go:51` `TelemetryDetailRetentionDays = 90`，`cmd/prune/main.go:162-203`
  `--client-events-days` 下限 90、默认 0 不清理），范围再大也只扫到保留期内数据；且表达式索引兜底。不成立。
- `SendMail` 的 `ON CONFLICT … WHERE period <> 'onetime'`（`mail.go:77,101`）：onetime 邮件无 DB 幂等
  这点曾被怀疑，但全仓 `SendMail(` 只有服务内定义、**无任何生产调用方**，经 API 不可达，非线上缺陷。
- SQL 拼接候选（均为编译期常量/白名单，安全）：`admin.go:359` auditRowSnapshot 动态表名、
  `service.go:1086` 动态列名 `walletColumns`、`stats.go:1679/1805` joinComma。
- `first_seen` 用「窗口内首访」口径（用户在 from 之前首访但在窗口内有事件会算成窗口内新用户）：
  设计 note 003 §2 明确写「该 user 在查询窗口内 MIN(...)」，是有意口径，非 bug。
- 埋点 DAU 的 `event_id <>` 去重、UTF-8 截断、迟到聚合：上一轮已挖尽并修复，本轮无新发现。

---

## §2 候选（低严重度，不建议派单）

### A1. 「Dn 已过去」的措辞差：实现把「当天未结束」也算已到（需产品确认，非确定缺陷）

- **严重度**：低（口径定义，非正确性 bug）。**file:line**：
  - `laiyipao/server/internal/domain/retention.go:24-27` `RetentionDay` 的
    `ready = !day.After(TelemetryDay(today))`，即 `day <= today` 就算 Ready；
  - `laiyipao/server/internal/service/retention.go:90-99` 据此置 `D1Ready/D7Ready`。
- **机制**：设计 note 003 §2 原文「只对『首访日 + n **已过去**』的 cohort 报 Dn」。若严格按
  「已过去」解，应为 `day < today`（该日整天结束）；实现按「已到」（`day <= today`），
  于是「昨天首访」的 D1=今天，今天尚未结束即 `D1Ready=true`，此时 D1 偏低且当天内还会增长。
- **复现/验证**：`domain/retention_test.go:37-40`（昨天首访 → D1=今天即 ready）、`:18-21`
  已把该行为**显式断言为期望**；实现 note 004 §1 也写明「> today 才算未来」。所以这是
  **已被测试与文档共同固化的有意口径**，只是措辞比设计 note 的字面宽。
- **是否建议派单**：**否**。这是产品口径确认项，不是可证伪缺陷：若要改，须同时改
  `RetentionDay` 判定、两条测试断言、note 003/004 措辞，并明确前端对「当天进行中的 Dn」的展示语义。
  仅在产品方认为「未结束的 Dn 不应标 Ready」时才立单；本轮不主动派。

---

## §3 门禁与验证输出（本轮实跑）

环境：Windows / go1.26.12；一次性 PG 用 `postgres:16-alpine`（容器名 `laiyipao-audit-t361-pg`，跑完已 `docker rm -f` 删除）。

```
$ cd laiyipao/server
$ go version
go version go1.26.12 windows/amd64

$ go build ./...
build exit=0                       # 通过

$ gofmt -l .
（无输出）                          # 通过

$ go test ./internal/domain/ -run Retention -count=1
ok  github.com/laiyipao/server/internal/domain  0.035s   # 通过

$ go test ./internal/service/ -run Retention -count=1 -v   # 带一次性 PG
--- PASS: TestAdminRetentionCohortsEmpty (2.93s)
--- PASS: TestAdminRetentionCohortsDedupAndBusinessDay (2.37s)
--- PASS: TestAdminRetentionCohortsFutureCohortNotReady (2.65s)
--- PASS: TestIngestEventsWithinRetentionStillAggregates (2.38s)
ok  github.com/laiyipao/server/internal/service  12.719s   # 通过
```

说明：首次无 PG 时 service 包 4 个带库用例因 5432 拒绝连接而 FAIL（环境缺库，非代码缺陷）；
起一次性 PG 后同命令全部 PASS，容器已删除。纯逻辑（domain）用例不依赖 PG，独立通过。
EXPLAIN 索引确认沿用实现 note 004 §3 的实测记录，本轮未重复造 5 万行数据。

---

## §4 结论

- 无新缺陷可派单；不立新任务。
- 唯一记录项 A1 是口径措辞的产品确认点，已被测试/文档固化，不建议派单。
- 未改任何产品代码；未 commit/push。
