# 留存 cohort 规模化取证（t420）：即时聚合 vs 物化 + 接口分页

- 日期：2026-12-19
- 任务：t420（attempt 2；attempt 1 被重新分配）
- 范围：只读取证 + 一次性 PG16 造夹具实测 + 本文件。未改任何生产代码，未动 git，未碰 .local.keys。

## 1. 结论（宁缺毋滥：不物化、不分页）

**即时聚合在 100 万行规模下热缓存稳定 152–170ms，满足「合理规模 <200ms」判据；不物化。
接口响应天然有界（最多 366 行 cohort，受窗口上限约束），不需分页。本轮不凑数改代码。**

| 目标 | 判定 | 依据 |
|---|---|---|
| 1) 取证写入点/增长速率/索引/EXPLAIN ANALYZE | ✅ 完成 | §2-§4 |
| 2) 即时聚合够快 → 不物化 | ✅ 成立 | 100万行热缓存 152–170ms（§4） |
| 3) 物化方案 | ❌ 不触发 | 无性能问题，按任务「若够快则不物化」分支走 Leave-It |
| 4) 接口分页 | ❌ 不需要 | 响应最多 366 行、~36KB，有界（§5） |

## 2. 写入点与增长速率（只读取证）

- **单一出口**：`miniapp/src/utils/telemetry.ts` 的 `track()` → 唯一网络调用 `request('/events/batch')`
  （telemetry.ts:8-9）；10 个白名单事件（:20-31），本地环形队列上限 200、单批 50（:12,65-66）。
- **每局战斗埋点量极低**：全 miniapp 页面里 `track(` 只有 3 处——`endgame.vue:27`（page_view）、
  `mail.vue:46`（signin）、`mail.vue:61`（page_view）。`battle_start`/`battle_end` 虽在白名单里，
  但当前页面代码**未调用**；`engine.ts` 的 `emit()` 是引擎内部事件，不进 telemetry。
  即每局战斗至多 1 条 page_view（结算页），远非「每局写 N 行」。
- **保留期上限**：`client_events` 是埋点明细，`cmd/prune` 按 `--client-events-days` 清理，
  下限 90 天（prune/main.go:163，注释 :54「只增不减的明细」由 prune 定期删）；日汇总
  `client_events_daily` 另存 13 个月。故明细表规模天然封顶在「90 天 × 日埋点量」，不会无限增长。
- **服务端写入**：`service/telemetry.go:99-139` 每条事件一条明细 INSERT（+ 日汇总 upsert），
  `ON CONFLICT (event_id) DO NOTHING` 幂等。

## 3. 索引（migrations 只读）

`00032_telemetry_events.sql` 建 3 个索引：

| 索引 | 定义 | 用途 |
|---|---|---|
| `idx_client_events_user_occurred` | `(user_id, occurred_at DESC)` | 按用户回溯 |
| `idx_client_events_event_occurred` | `(event, occurred_at DESC)` | 按事件回溯 |
| `idx_client_events_day` | `((occurred_at AT TIME ZONE 'Asia/Shanghai')::date)` | **留存查询的日期表达式谓词** |

`00039` 另建 `idx_client_events_occurred (occurred_at)` 供 prune 用。retention SQL
（`service/retention.go:51-74`）的 `WHERE` 写在业务日表达式上，命中 `idx_client_events_day`（见 §4）。

## 4. EXPLAIN ANALYZE 实测（一次性 PG16，容器 lyp-t420-pg，用完即删）

夹具：`postgres:16-alpine`，复刻 00032 的 `client_events` + 3 索引；`generate_series` 造
10 万 / 100 万行，user_id 取 40000 循环（形成首访/留存重复访问），业务日分布到 90 天
（模拟保留期），`ANALYZE` 后测。查询为 `retentionCohortSQL` 逐字（参数注入）。

| 规模 / 窗口 | 扫描路径 | Execution Time | 备注 |
|---|---|---|---|
| 10 万行 / 21 天 | **Seq Scan**（全表） | 317ms | 数据全在窗口内，优化器判全扫更快；JIT 编译 39ms |
| 100 万行 / 21 天宽窗口 | **Bitmap Index Scan on idx_client_events_day** | 541ms（JIT on）/ 225ms（JIT off） | 索引命中 233k 行；JIT 编译占 278ms |
| 100 万行 / 近14天窄窗口 | **Bitmap Index Scan on idx_client_events_day** | 540ms（JIT on）/ 221ms（JIT off） | 与宽窗口几乎相同 |
| 100 万行 / 热缓存 ×5（JIT off） | Bitmap Index Scan | **208 / 170 / 168 / 153 / 170ms** | 稳定态 152–170ms |

**关键读数**：
- 索引确实被使用（100 万行跨 90 天、筛 21 天时选择性好 → Bitmap Index Scan）；
  10 万行小表全在窗口内时走 Seq Scan 是优化器的正确选择，不是问题。
- 100 万行冷启动 JIT on 540ms 的绝大部分是**一次性 JIT 编译**（278ms），
  执行本身（JIT off）220ms；pgx 长连接下 prepared plan 可复用，热缓存稳定 152–170ms。
- 真实数据量远低于夹具：当前页面几乎不调用 battle 埋点，且明细只留 90 天；
  100 万行已是相当保守的上界压测。

**判定**：即时聚合在 100 万行规模热缓存 <200ms，有表达式索引支撑、有 90 天保留期封顶，
物化（`event_cohorts` 定期写入 + 一致性维护）会引入口径漂移与额外运维成本，收益不成立。
按任务「若够快则不物化」分支，Leave-It。`event_cohorts` 占位表维持原状（不写不读）。

## 5. 接口分页判定（不需补）

- `GET /api/v1/admin/retention` 返回 `[]RetentionCohortView`（`handlers_retention.go:18-37`），
  一行一个首访日 cohort。
- 行数上界 = 窗口天数 ≤ `MaxRetentionWindowDays = 366`（`service/retention.go:27-32`，
  服务层强制校验）；默认窗口 14 行。每行 6 字段、~100 字节 → 响应上界 ~36KB。
- 「响应可增长」条件不成立（有界且很小），按任务第 4 项「若接口响应可增长则补上」的
  前提不满足，不补 page/page_size。前端无需同步。

## 6. 门禁（全 exit 0）

```
$ go build ./...                              # BUILD_EXIT=0
$ go vet ./internal/service/ ./internal/httpapi/ ./internal/domain/   # VET_EXIT=0
$ gofmt -l internal/ cmd/                     # 无输出，GOFMT_EXIT=0
$ docker rm -f lyp-t420-pg                    # DOCKER_RM_EXIT=0，无残留
```

本轮未改生产代码，故未跑带库定向测试（t351 note 024 已实测 10 条全过）；admin 前端未改，未跑 vitest。

## 7. 未验证 / 残留（如实）

- 夹具是 `generate_series` 合成数据（user_id 循环、事件均匀分布），非真实用户行为分布；
  真实 DAU 集中度、事件峰谷可能改变聚合耗时，但 90 天保留期 + 索引 + 当前极低的埋点调用量
  使实际规模远低于 100 万行上界。
- 未在 pgx prepared-statement 的真实服务路径上计时（用 psql 等价 SQL 代替）；
  JIT 行为与 prepared plan 复用在 psql 与 pgx 间一致（均为服务端 JIT），但生产配置的
  `jit_above_cost` 等参数可能不同，生产实测未做。
- 结论基于本地一次性 PG16；未上生产库压测。若将来埋点调用量显著上升（如补上 battle_start/end
  且 DAU 大增），应重跑本 note 的 EXPLAIN 矩阵再决定是否物化。
