# laiyipao/server 性能审计（第二轮，只读）

- 日期：2026-12-16
- 范围：`laiyipao/server` 非测试代码（约 43k 行），对照 `migrations/00001–00033` 实际索引
- 基线：HEAD `75feddba7`（上一轮 N+1 修复 `e76696018` 已在历史中）
- 限制：静态审计，无 `EXPLAIN`、无基准实测；只有「100 条事件上限」「167,124 字节配置」「30s TTL」等是代码里的确定值，耗时均为推算

## Top 5

| # | 发现 | 位置 | 类别 | 严重度 |
|---|---|---|---|---|
| 1 | 埋点入库逐条 2 次串行往返（最坏 100 次/请求），DAU 子查询逐条执行 | `internal/service/telemetry.go:78-105` | N+1 / 循环查询 | 高 |
| 2 | 关卡权威缓存持**写锁**做 DB I/O 与 100 次关卡生成，TTL 到期时所有读方排队 | `internal/service/level_authority.go:145-186` | 持锁 I/O | 高 |
| 3 | 读邮件列表前固定执行 3 条写语句（周期邮件 + 日状态 upsert） | `internal/service/mail.go:88-93,110` | 读路径写放大 | 中 |
| 4 | 每请求重新 marshal + SHA-256 167KB 配置，同一请求最多 3 次 | `internal/service/service.go:1618-1790`；`httpapi/routes.go:791,795` | 可缓存数据每请求重建 | 中 |
| 5 | 重算闸门持 `g.mu` 期间查 10 分钟窗口聚合 | `internal/service/recompute_gate.go:364-423,593-598` | 持锁 I/O | 中低 |

### 1 埋点批量入库
- 单事务内每条事件 2 条 Exec：明细 `INSERT ... ON CONFLICT (event_id) DO NOTHING` + 日汇总 upsert；`TelemetryBatchMaxEvents = 50`。
- 日汇总里的 `dau_count` 增量带相关 EXISTS（`event = $2 AND (occurred_at AT TIME ZONE 'Asia/Shanghai')::date = $1::date AND user_id = $5 AND event_id <> $6`）。有表达式索引 `idx_client_events_day`（`migrations/00032_telemetry_events.sql:23`）与 `(user_id, occurred_at DESC)`（`:19-20`），不是全表扫，但每条事件都跑一次。
- 修法：明细改 `pgx.Batch` 或多值 `INSERT ... SELECT * FROM unnest(...)`；汇总先按 `(day, event, page, level_id)` 分组，每组一条 upsert；DAU 每组先做一次有界范围查询再按组内首条 +1。
- 验证：`pg_stat_statements` 对比 calls/耗时；`dau_count/event_count` 与旧实现逐行对拍的 property test（同批重复维度、跨天边界、事件已存在）；`EXPLAIN (ANALYZE, BUFFERS)`。
- 风险：DAU 语义必须逐位保持；批量错误需带 event_id 定位。

### 2 关卡缓存锁外加载
- `levelAuthorityCache.get` 在 `c.mu.Lock()` 内完成 levels 全表读、level_waves 全表读、每关 `GenerateLevel`、每波 spawns 反序列化；写锁期间 `/config`、`/levels/:id`、开战、结算全部阻塞；无 singleflight。
- 修法：锁外加载到局部变量 + singleflight（或 `atomic.Pointer[snapshot]`），锁内只替换指针；保留双检与冷启动降级。
- 验证：假 source 睡眠 50ms 的并发测试（50 goroutine，断言只加载一次、读方等待不超过一次加载）、`-race`。

### 3 邮件读路径
- 唯一索引 `migrations/00033_mail_closure.sql:13`，列表索引 `:15`。
- 修法：按周期 ensure（内存记录 `(user_id, period_start)`）、两条模板 INSERT 合并多值、`EnsureMailDailyState` 挪到周期边界/领奖路径。
- 验证：稳态 N 次 `ListMails` 只有 1 条 SELECT（`pg_stat_statements`）；跨日后首次列表仍补发；并发列表。

### 4 配置序列化/哈希记忆化
- `gameConfig` 每次调用都 `summaryLevels`（100 关重新分配）+ `json.Marshal(GameConfig)` + `sha256`，无记忆化；`/config?if_version=` 在版本不等时最多 3 次，advice/recommendation 各 2 次。
- 修法：按「关卡快照代次 + 静态配置指针」记忆化；路由复用已算好的 version；`summaryLevels` 结果可存进 levelAuthority 快照。
- 验证：`BenchmarkGameConfigVersion`；改表并 invalidate 后 version 必须变化；保留 `TestConfigJSONBytesMatchesStructMarshal`。

### 5 RecomputeGate
- enforce 档每次 Decide 在锁内做 10 分钟窗口 `COUNT(*) FILTER (WHERE mismatched_fields <> '{}')`（`migrations/00015_settle_recompute_audit.sql:119-120` 有索引）。
- 修法：锁内只读快照，锁外查询，再取锁 CAS 降级；或给 rate 加 1s 短缓存。
- 验证：注入 sleep 50ms 的 rateFn，断言 `Mode` 不被阻塞、降级只发生一次、`-race`。

## 其它低优先

- `ttlcache.go:140-190`：`flush()` 不清 `inflight`，在途加载可能把旧值 `put` 回去（陈旧最多一个 TTL）→ 加 generation 计数。
- `httpapi/routes.go:697,706,713`：`upgradeSkill` 同一请求两次 `LoadMeProfile` + `LoadWallet`。
- `game.go:300` 与 `:416`：同一结算请求技能/槽位读两遍。
- `adminapi.go:1742-1768`：批量建码每码 savepoint（100 码最坏 300 次往返）。
- `stats.go:527`：`nickname ILIKE` 无 trigram 索引，全表扫。
- `service.go:1749-1761`：`configJSON.mu` 持锁期间 `buildConfigJSONParts` 可能触发关卡读库。

## 非问题（看起来慢，实际有明确取舍或已有优化）

- `ResolveUser` 每请求主键点查（换取封禁即时生效）。
- `LoadWallet`：`n=0` 不写库，写时 `FOR UPDATE` 重算 + `UPDATE ... RETURNING`。
- 榜单 `ORDER BY score LIMIT 200` 走 `idx_user_progress_power`（`00022:27` / `00028:62,65`）。
- `AdminDashboard` 6 段并行 + 30s 缓存 + singleflight。
- 后台列表 OFFSET 有硬上限，用户/战报走 keyset。
- `battle_records` / `user_progress` 触发器是写分片计数器，不是 N+1。
- `LoadBuildSnapshot` 5 条查询用 `pgx.Batch` 一次往返。
