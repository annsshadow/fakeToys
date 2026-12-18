# laiyipao 服务端第四轮审计：事务 / 并发 / 错误语义 / SQL 边界（只读）

- 日期：2026-12-19（任务指定的文件名日期；工作树取证时间为 2026-12-18）
- 方式：只读。`文件:行号` 以写作时的工作树为准，未改任何代码。
- 结论先行：**找到 3 条建议派单的真实候选（C1/C2/C3），2 条低严重度候选（C4/C5），2 条需产品拍板的疑似项（C6/C7）**。
  C1 是唯一「确定性可复现 + 修复面小」的一条；C2 是容量风险；C3 是边界数据下的静默漏行。

---

## §1 扫描面逐项结论

### 1) 事务与锁

- `BeginTx` 在生产代码里只有一处：`internal/service/adminuserdetail.go:123`（`RepeatableRead` + `ReadOnly`，为了一次一致的用户行快照）。其余跨语句写都走 `store.DB.Tx`（`pgx.BeginFunc`，默认 Read Committed）。
- **同一事务内先读后写同一行**：检查了 `AllocateMastery`（`progression.go:82-114`，第一步就是 `SELECT mastery_points … FOR UPDATE`）、`UpgradeSkill`（`loadout.go:184-217`，先 `FOR UPDATE` 技能行）、`Buy`（`economy.go:1043+`，限购先锁钱包行）、`SignIn`（`economy.go:463+`，PK 插入是互斥点）、`ClaimMail`（`mail.go:161-211`）、`ChallengeDefense`（`progression.go:964+`，行锁+升序预锁）。**未发现新的无锁读-改-写**。
- **两条独立单语句被当成一个一致视图**：`AdminUserDetail` 的用户行在快照事务里，其余 9 段在事务提交后用池查询（`adminuserdetail.go:120-122` 的注释已说明这是有意的）。除此之外没有发现把两次独立查询当一致视图的新例子。
- **锁序**：发现一对真实反向锁序，见 **C1**。

### 2) 并发与幂等

- 幂等：`RunIdempotent`（`idempotency.go`）的键与业务同事务写入，并发同 key 由 PK `ON CONFLICT` 阻塞；`00040` 只补了过期清理索引。上一轮已核，无新发现。
- 缓存失效：`InvalidatePlayerLevels` 的调用点都在写事务成功返回之后（`adminapi.go:476`、`:549`、`stats.go:1706`、`:1941`）；shop/economy/announcements 的 `flush` 同样在提交后。无「提交前失效」。
- 读-改-写窗口：`AllocateMastery`、`Buy`、`SignIn` 等均已用行锁/条件写闭合。**新发现**的是 `MyBattleHistoryPage` 的 keyset 游标（**C3**，不是锁，而是「游标与排序键不同源」）。
- 连接放大型并发：`AdminUserDetail` / `AdminDashboard` 在一次请求里并行开多条池连接（**C2**）。

### 3) 错误分类与 HTTP 语义

- 上一轮修过的：`UpgradeSkill`（`loadout.go`，已修）、后台发币 int4（已修）。
- 仍在的同类点（上一轮已作为低严重度记录，本轮不重复报为新缺陷）：`ChallengeDefense` 把 `SELECT defenses` 的任何错误报成 `ErrNotFound`（`progression.go:1016-1021`）；`Redeem` 的诊断读失败被吞成「兑换码已被抢完」（`economy.go:838-852`）。列在 §2 的「已知」里。
- 未发现把内部错误透传成 200 的地方。

### 4) SQL 正确性

- `ON CONFLICT`：`SaveDefense`（`progression.go:771-779`）、`bumpTasks`、`grantToken` 正方向、`ensurePeriodicMails`、`equipGem` 的幂等分支都正确用 upsert；未发现裸 INSERT 撞唯一键的新位置。
- `RETURNING` / `LEAST` 夹取：`LEAST` 的两处历史缺陷（体力上限、护甲）都已修，本轮复查 `service.go:1474`、`:1527` 已是 `GREATEST(energy, LEAST(...))`。
- `LIMIT/OFFSET` 与 count：抽查 `AdminListBattles`、`AdminListUsersPage`、`AdminListRedeemCodes`、`AdminListOrders`、`AdminListAuditLogs` 的 COUNT WHERE 与列表 WHERE 逐字一致（含占位符重映射），未发现新分歧。
- **新发现**：`MyBattleHistoryPage` 的 `id < cursor` 与 `ORDER BY created_at DESC, id DESC` 不同源（**C3**）。
- 边界值：`offlineRewards` 用 Go 时钟结算、DB 时钟落库（**C5**）。

### 5) 可观测性

- access log 的身份字段已有隐私边界测试；**错误日志**里仍打印完整 URL（含查询串），见 **C4**。
- `/metrics` 上一轮修过元数据重复（已挖尽，不重报）。

---

## §2 候选清单（按「可证伪性 × 影响面」排序）

### C1（建议派单）Logout 与封禁/改密在 users ↔ refresh_tokens 上反向加锁 → 可死锁

- 位置：`internal/service/service.go:775`（`UPDATE refresh_tokens SET revoked_at`）→ `:796`（`UPDATE users SET guest_token`）；对手是 `internal/service/stats.go:789`（`UPDATE users SET status`）→ `:802`（`UPDATE refresh_tokens …`），`AdminResetPlayerPassword` 同样 `stats.go:925` → `:929`。
- 当前行为：Logout 先锁 refresh_tokens 再锁 users；封禁/重置密码先锁 users 再锁 refresh_tokens。
- 为什么是缺陷：ABBA。运营封禁/重置密码与玩家登出并发时，两边互等 → PG `40P01` → 双方 500。与已修的 SettleBattle/领奖同族，但是**另一对资源**。
- 测试怎么红：沿用 `settle_lock_order_test.go` 的 `pg_locks` 观测法。阻塞事务先 `SELECT … FROM refresh_tokens WHERE user_id=$1 FOR UPDATE`；起 Logout（卡在 refresh_tokens 队列第一）；起 AdminSetUserStatus（先拿到 users 行锁，再排队 refresh_tokens）；释放阻塞事务 → Logout 拿到 refresh_tokens 后等 users，封禁等 refresh_tokens → 必现 40P01。断言「两边都不返回 40P01」。
- 修复方向：Logout 事务开头先 `SELECT id FROM users WHERE id=$1 FOR UPDATE`（与封禁/改密同序），或统一约定「users 先于 refresh_tokens」。不改变语义（Logout 本来就要写 users 行）。
- 风险：低。多一次行锁，登出本来就写 users。

### C2（建议派单）AdminUserDetail 单请求最多占用 DB_MAX_CONNS 条连接

- 位置：`internal/service/adminuserdetail.go:123`（快照事务占 1 条）+ `:192-198`（`seg` 每段一个 goroutine）+ `:206`、`:224`、`:233`、`:242`、`:266`、`:275`、`:330`、`:357`、`:383`（9 段）；函数自己的注释 `:96` 就列了「Loadout 1 + equipment 1 + AdminListBattles 2 + verifications 1 + …」。`AdminDashboard` 同样 6 段并行（`stats.go:392-400`）。
- 当前行为：一次后台详情请求可同时占 10 条连接（默认 DB_MAX_CONNS=10）。
- 为什么是缺陷：这是**连接放大的并发面**。两个后台详情并发就超过池上限，请求在 `DB_ACQUIRE_TIMEOUT`（默认 5s）后拿 503；同时玩家请求被挤到排队。不是正确性错误，是容量/可用性风险（R89 F2 的同一形态）。
- 测试怎么红：用 `cfg.DBMaxConns=4` 起服务，两个 goroutine 同时 `AdminUserDetail`，断言都不返回 `acquire db connection` 超时错误；旧实现下至少一个会超时（或把并发度上限断言成 ≤4）。
- 修复方向：给 9 段加并发上限（如 `errgroup.SetLimit(cfg.DBMaxConns-2)` 或固定 4），或让非关键段复用快照事务的连接串行跑。
- 风险：中。会增加详情页延迟；需要挑一个「并发度 × 延迟」的平衡点。

### C3（建议派单）战报历史的 keyset 游标与排序键不同源，边界下漏行

- 位置：`internal/service/economy.go:1366`（`WHERE … AND id < $N`）+ `:1373`（`ORDER BY created_at DESC, id DESC`）；注释 `:1338-1343` 声称「id 与 created_at 同序」。
- 当前行为：游标只用 `id`，排序却先按 `created_at`。
- 为什么是缺陷：`created_at` 是事务开始时的 `now()`，`id` 是插入时取的序列值。长事务先开始、后插入 → **更大的 id 配更早的 created_at**。设 id=199（created_at=T2）、id=200（created_at=T1<T2），按 created_at DESC 是 199,200；第一页 limit=1 拿到 199，游标 `id < 199` → 200 **永远不会返回**。
- 测试怎么红：直接插入上述两行（id 与 created_at 手工错序），`MyBattleHistoryPage(limit=1, cursor=199)` 断言返回 200；旧实现返回空。
- 修复方向：排序改 `ORDER BY id DESC`（id 本身就是游标，语义是「最近」），或把游标改成 `created_at:id` 复合编码（破坏旧客户端，需产品拍板）。前者一行改动、显示顺序只在异常错序时不同。
- 风险：低（前者）；中（后者，客户端契约变更）。

### C4（低）错误日志把完整 URL（含查询串）写进日志

- 位置：`internal/httpapi/httperr/httperr.go:109-111`（`logWarn/logError` 打印 `c.OriginalURL()`）。
- 当前行为：4xx/5xx 的错误日志包含 `?keyword=<昵称>` 这类查询串。
- 为什么可能是缺陷：仓库对「昵称不得进日志」有明确口径（access log 的身份字段），而错误日志是另一个出口。`TestAccessLogPrivacyBoundary` 只覆盖 access log 中间件。
- 测试怎么红：带 keyword=敏感昵称 请求一个会失败的 admin 端点，捕获 stderr，断言不含该昵称；旧实现含。
- 修复方向：错误日志只打 `c.Path()`，或对查询值做白名单。
- 风险：低，但会减少排障信息（可保留参数名、去掉值）。

### C5（低）离线收益用 Go 时钟结算、DB 时钟落库

- 位置：`internal/service/economy.go:723`、`:760`（`s.offlineRewardFor(lastClaimAt, time.Now())`）与 `:770`（`SET last_claim_at = now()`）。
- 当前行为：结算用进程时钟，写回用数据库时钟。
- 为什么可能是缺陷：两钟偏差时（DB 快）`last_claim_at` 落在未来，下一次 `elapsed < 0` 被夹成 0 → 那段时间的挂机收益被吞。同主机偏差通常毫秒级，故低。
- 测试怎么红：把 `last_claim_at` 置为 `now() + 1h`（模拟 DB 快 1 小时），再领取：旧实现 coin=0 且不清零；期望是「不吞时间」——需要先把时间口径统一。
- 修复方向：两条语句都用 DB `now()`（或都给 `nowFunc` 注入）。
- 风险：低。

### C6（需产品拍板）埋点白名单与禁用词表自相矛盾：`token_id` 永远被剥掉

- 位置：`internal/domain/telemetry.go:60-62`（battle_start/end/abandon 的允许属性含 `token_id`）vs `:70-72`（禁用片段含 `"token"`）。
- 当前行为：白名单先放行、禁用词表再否决 → `token_id` 永远不落库。
- 为什么可能是缺陷：白名单显式列了它，说明想看；而 `token_id` 不是凭证（是战报 token 的自增 id）。反面理由：禁用词表是刻意的第二道闸，「宁可多剥」。
- 测试怎么红：`SanitizeTelemetryProps("battle_end", {"token_id":"42"})` 断言保留 `token_id`；旧实现返回空。
- 修复方向：由产品决定——要么从白名单删掉（承认不需要），要么把 `token_id` 从禁用词表豁免（精确键，不按子串）。
- 风险：低。涉及隐私口径，需拍板。

### C7（需产品拍板）业务时区有两个来源

- 位置：`internal/domain/telemetry.go:15`（固定 +08:00）与 `internal/config/config.go:129`（`BusinessTimeZone = "Asia/Shanghai"`）。
- 当前行为：两处独立定义。当前等价（Asia/Shanghai 1991 后无夏令时），改 `BusinessTimeZone` 时埋点日界不会跟着变。
- 为什么可能是缺陷：同一条「业务日界」定义写了两份，漂移不报错。为什么可能不是：domain 不能 import config（分层），固定偏移是有意避免 tzdata 依赖。
- 测试怎么红：改 `config.BusinessTimeZone` 成 `UTC` 后断言 `domain.TelemetryDay` 跟着变；旧实现不变。
- 修复方向：把常量下移到 domain（或加一条「两处必须相等」的守卫测试）。
- 风险：低。

---

## §3 已挖尽、不要再报

- 钱包/结算 CTE 往返、批量建码 savepoint、埋点 `pgx.Batch`、`/config` 记忆化、熔断锁外查询、`ttlCache` 写后失效/`flush` inflight 竞态、阵型预设并发（23505/40P01）、`AdminUserDetail` 同快照、最近验真索引、`admin_users_count_cache` 满表清空、最短时长与通关判据、熔断率混入 S 段、`smoke_restore` 关卡来源、分页 ORDER BY 缺 tie-break、玩家侧 IDOR、admin 写路由守卫、SettleBattle 钱包锁序、埋点 UTF-8 截断、`levels.enabled`、后台发币 int4、`UpgradeSkill` 错误分类、`/metrics` 元数据、被动体力夹取、`accessAgg` top-N 容量清理、幂等键过期清理索引、`verifier_id` 索引。
- 本轮另核但**不是缺陷**：`AdminRegenerateLevels` 不覆盖 `levels.enabled`（`stats.go:1894-1900` 的 UPDATE 不含该列）；`SaveDefense` 的 upsert 有 `ON CONFLICT (owner_id)`（`progression.go:771-779`）；`exportBuffer` 的 `WriteString` 绕过字节预算——唯一直接调用是 3 字节 BOM，无实际影响；`AdminUpdateLevelWaves` 未知敌人的报错顺序来自 map 迭代（可读性小瑕疵，非缺陷）。

## §4 限制

- 只读盘点，没有为 C1–C7 实跑红灯（任务要求只盘点）。C1/C2/C3 的测试方案按已有同类用例（`settle_lock_order_test.go`、`challenge_lock_order_test.go`、`openTestService` 的 DBMaxConns）给出，可直接派单。
- 全量并发/故障注入需要一次性 PG 与较长运行时，未在本轮执行。

