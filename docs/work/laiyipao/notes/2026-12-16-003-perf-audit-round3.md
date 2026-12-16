# laiyipao/server 性能审计（第三轮，只读）

- 日期：2026-12-16
- 范围：`laiyipao/server` 非测试代码，对照 `migrations/00001–00033` 实际索引
- 性质：**只读审计**，未改任何产品代码，未 git add/commit/push
- 基线：当前工作树；前两轮 Top5 已全部落地（埋点批量、关卡缓存锁外加载、邮件读路径写放大、配置版本记忆化 + `/config` 字节缓存、熔断锁外查询），另含本团队 t2「批量建码 300→1 往返」修复
- 实测条件：docker 容器 `lyp-serde-pg`（回环测试库）。库规模：`users=427`，`battle_records / replay_verifications / settle_recomputes / client_events / user_tasks` 均 **0 行**。用 `EXPLAIN` 验证查询计划**形状**；小样本库无法做大数据量基准，凡「随量线性增长 / N 万行」均为**结构性推算**，已明确标注，不冒充实测耗时

## 方法与口径

- 静态：全目录 grep 全表扫（`ILIKE '%…%'`、`GROUP BY` 子查询）、持锁 I/O、循环内查询、单请求重复加载四类模式，逐处读实现确认语义与错误优先级。
- 索引：把每个候选 SQL 的 WHERE/JOIN 列与 `migrations/` 里的 `CREATE INDEX` 逐条比对，确认「有索引可用」还是「裸全表扫」。
- 实测：对两个代表性查询做 `EXPLAIN`，只用来**证明计划形状**（是否 Seq Scan / GroupAggregate），不用来给出耗时量级。
- 不重复前两轮已修项；只在发现其**遗留或回归**时点名（见「前两轮修复核查」）。

## Top 5

| # | 发现 | 位置 | 类别 | 代价量级 | 严重度 |
|---|---|---|---|---|---|
| 1 | 用户详情页验真统计仍是全表 `GROUP BY`（「两阶段」修复只改了列表页，漏了详情页） | `internal/service/adminuserdetail.go:115-135`（子查询 `:124-131`） | 全表扫 / 修复遗漏 | 每查 1 个用户，全服验真明细聚合 1 次；O(验真总行数) | 高 |
| 2 | 用户详情页「最近验真记录」按 `verifier_id` 查，该列无任何前导索引 | `internal/service/adminuserdetail.go:251-256`；索引见 `migrations/00004_battle.sql:72`、`00017:77`、`00018:82` | 缺索引全表扫 | 每次详情页对 `replay_verifications` 全表扫 1 次 | 中高 |
| 3 | `nickname ILIKE '%kw%'` 前导通配无 trigram 索引（列表/导出/防线多入口） | `internal/service/stats.go:527`、`:681`；`internal/service/adminapi.go:456` | 全表扫 | 运营按昵称搜索 = 全表扫 `users`，随注册量线性增长 | 中 |
| 4 | `grantWallet` 每币种 2 条串行往返，落在结算最热写事务内 | `internal/service/service.go:995-1047` | 循环查询 / N+1 | N 币种 2N 往返（掉落常 2–3 币种 → 4–6 条） | 中 |
| 5 | 技能升级单请求两次完整构筑加载 | `internal/httpapi/routes.go:697`、`:706`（配合 `:701`、`:710`） | 单请求重复加载 | 每次升级约多 1 套构筑读（5 表 batch + 关卡摘要 + 评分） | 中低 |

---

### 1 用户详情页验真统计仍全表 `GROUP BY`（高）

**位置**：`internal/service/adminuserdetail.go:115-135`，核心子查询 `:124-131`。

**现象**：`AdminListUsers`（`stats.go:574-652`）已在第 12 轮改成两阶段——先取页内 ≤50 个 id，再 `WHERE br.user_id = ANY($1)` 聚合验真计数，代价与页大小成正比（其注释 `:574-578` 明写「原实现对 `replay_verifications⋈battle_records` 做全表 GROUP BY，每次翻页都为 50 人付整张明细表的代价」）。但 `AdminUserDetail` 的「列表那一行」查询——注释还特意声明「与 `AdminListUsers` **逐字同形**」（`:111`）——并未同步，仍是：

```sql
LEFT JOIN (
  SELECT br.user_id, COUNT(*) AS checked,
         COUNT(*) FILTER (WHERE NOT rv.matched) AS mismatched
  FROM replay_verifications rv
  JOIN battle_records br ON br.id = rv.battle_id
  GROUP BY br.user_id
) v ON v.user_id = u.id
WHERE u.id = $1
```

只为取**一个**用户的两个计数，却先把全服验真明细按用户聚合一遍。

**代价量级**（EXPLAIN 实测计划形状，行数为推算）：测试库两表 0 行时计划为
`Nested Loop Left Join → Index Only Scan(users_pkey) + GroupAggregate → Nested Loop → Seq Scan(replay_verifications) + Seq Scan(battle_records)`，cost 0.03。空表看不出量级，但**结构**是确定的：子查询无 WHERE 限制，PG 必须扫完整张 `replay_verifications` 并与 `battle_records` join 后 GROUP BY。这两表都是 append-only 且随运营验真持续增长；推算 1 万行验真明细 = 每打开一次用户详情就聚合 1 万行取 1 个数。列表页已付 O(页大小)，详情页仍付 O(全表)，同一运营流程里两处口径不一致。

**修法草案**：照搬列表页两阶段。第一段去掉 `v` 子查询，只查用户行（`id/nickname/is_guest/status/p/wallet/时间`）；第二段单独发一条
`SELECT br.user_id, COUNT(*), COUNT(*) FILTER (WHERE NOT rv.matched) FROM replay_verifications rv JOIN battle_records br ON br.id = rv.battle_id WHERE br.user_id = $1 GROUP BY br.user_id`，
回填 `VerifyChecked/VerifyMismatched`，无行时维持 `COALESCE(...,0)`。保留 `:101-105` 注明的「用户行段顺序执行、`ErrNotFound` 优先」语义。

**风险**：低。两段错误优先级须维持（用户行查询先、`ErrNotFound` 先返回）；空聚合结果回填 0，不能变成 NULL。

**验证方式**：复用 `admin_users_verify_stats_test.go` 同款数据（多用户 + 多次验真），断言详情页 `checked/mismatched` 与列表页逐值一致；`EXPLAIN` 断言第二段走 `idx_battle_records_user`（`00004_battle.sql:45`）而非全表扫。

---

### 2 用户详情页「最近验真记录」按 `verifier_id` 查无索引（中高）

**位置**：`internal/service/adminuserdetail.go:251-256`。

**现象**：

```sql
SELECT id, battle_id, verifier_id, ...
FROM replay_verifications
WHERE verifier_id = $1
   OR battle_id IN (SELECT id FROM battle_records WHERE user_id = $1)
ORDER BY id DESC LIMIT 10
```

`replay_verifications` 的实际索引（`migrations/` 全量核对）：
- `idx_replay_verifications_battle (battle_id)` — `00004_battle.sql:72`
- `idx_replay_verifications_unique (battle_id, COALESCE(verifier_id, admin_verifier_id), actual_hash)` — `00017:77` / `00018:82`（均以 `battle_id` 打头）
- `idx_replay_verifications_admin (admin_verifier_id, created_at)` — `00011:65`，且**在同文件 `:73` 被 DROP**

**没有任何以 `verifier_id` 打头的索引**。OR 两侧：`battle_id IN (…)` 能用 `idx_replay_verifications_battle`，但 `verifier_id = $1` 无索引可用；PG 面对这种 OR 通常选 `Seq Scan + filter`，`LIMIT 10` 只在扫到 10 条匹配后提前停，最坏仍全表。

**代价量级**：每次打开用户详情，对 `replay_verifications` 再全表扫 1 次；与 #1 叠加，详情页一次打开两次触达该表全表。表随验真累积增长，线性放大。

**修法草案**：二选一。
(a) 加 `CREATE INDEX ... ON replay_verifications (verifier_id, id DESC)`（append-only 表，写放大有限，需评估验真写入频率）；
(b) 把 OR 拆成两条各 `LIMIT 10` 的查询（一条按 `verifier_id`、一条按 `battle_id IN`），内存合并按 id 去重排序取前 10——避免 OR 破坏索引选择。

**风险**：(a) 每次验真 INSERT 多维护一个索引，写入变慢、占用增大；(b) 需正确处理两路结果 id 去重与 `ORDER BY id DESC` 的统一排序。

**验证方式**：造 N 条不同 `verifier_id` 的验真记录，`EXPLAIN` 断言方案 (a) 走新索引 `Index Scan`、方案 (b) 两条各自走索引；对比加索引前后详情接口 P95。

---

### 3 `nickname ILIKE '%kw%'` 前导通配无 trigram 索引（中）

**位置**：`internal/service/stats.go:527`（`AdminListUsers`）、`stats.go:681`（`AdminExportUsers`）、`internal/service/adminapi.go:456`（防线列表 `d.name ILIKE $4 OR u.nickname ILIKE $4`）。

**现象**：三处都是 `ILIKE $pattern`，`pattern = "%" + escaped + "%"`（如 `stats.go:674-675`）——前导通配，btree 完全用不上。`migrations/` 全量核对：**无 `CREATE EXTENSION pg_trgm`，无任何 GIN/GiST 索引**，users.nickname 上只有主键与 `idx_users_openid`。

**代价量级**（EXPLAIN 实测计划形状）：keyword 为空时 `$1 = ''` 短路，计划走 `Index Scan Backward using users_pkey`，无代价；**只要 keyword 非空**，`ILIKE '%kw%'` 只能顺序扫 `users`。测试库 427 行；生产随注册量线性增长。导出路径（`AdminExportUsers`）上限 10 万行，同型全表扫后还要做多表 LEFT JOIN 与验真聚合。

**修法草案**：`CREATE EXTENSION IF NOT EXISTS pg_trgm` + `CREATE INDEX CONCURRENTLY ... ON users USING gin (nickname gin_trgm_ops)`；`adminapi.go:456` 的 `d.name` 同理评估。GIN 是候选集 + recheck，ILIKE 语义精确不变。

**风险**：`pg_trgm` 扩展需确认目标库可用且 DBA 允许；GIN 索引增大写入成本与存储；1 字符关键词 trigram 无法缩小候选集，会退回近似全扫，需保留现有兜底行为与上限。

**验证方式**：造 1 万行 users，`EXPLAIN` 对比 `ILIKE '%ab%'` 前后（`Seq Scan` → `Bitmap Index Scan`）；跑 `TestAdminSearchNeverMatchesGuestToken`、`admin_export_users_test.go` 与 `admin_users_ilike_test.go` 确认语义与转义不变。

---

### 4 `grantWallet` 每币种 2 条串行往返（中）

**位置**：`internal/service/service.go:995-1047`，被结算 `SettleBattle`（`game.go:517`）与商城等写路径调用。

**现象**：`for currency, delta := range deltas` 内每个非零币种发两条语句——`UPDATE user_wallets ... RETURNING balance`（`tx.QueryRow`，`:1034`）与 `INSERT wallet_flows`（`tx.Exec`，`:1040`）。掉落常含 coin + energy(+gem) 等 2–3 币种，即 4–6 条串行往返，全部落在结算写事务内。

**代价量级**：N 币种 = 2N 条往返（结构性推算，固定成本）。R81 已把战报 INSERT 挪到 COMMIT 前、把热点行守锁时间压到 ~1ms（`game.go:491-499`），此处循环往返是那段优化之后仍在的额外固定开销。

**修法草案**：用 `tx.SendBatch` 把 N 组 `(UPDATE RETURNING, INSERT flow)` 按币种稳定顺序入队，一次网络往返；按序读 batch 结果，遇 `ErrNoRows`（扣减不足）即停并保留 `:1036` 的 `ErrBadInput` 文案。备选：服务端 CTE 一次 UPDATE 多列 + 一条多值 INSERT，但逐币种 balance 不同、扣减校验独立，CTE 复杂度更高，优先 batch。

**风险**：batch 内某条失败时其后语句可能已执行——但整段在事务内，最终 `return err` 触发回滚，与现状「首条失败即全批回滚」语义一致；错误归因须按入队顺序读结果，不能并发读乱序。

**验证方式**：新增 `countingTx`（包内已有同名类型，复用 `bump_tasks_roundtrip_test.go:31`，勿重复定义）包裹测试，断言 N 币种时 `SendBatch` 调用 1 次；复用 economy 的余额不足/道具消费用例，确认 `ErrBadInput` 文案与回滚范围不变。

---

### 5 技能升级单请求两次完整构筑加载（中低）

**位置**：`internal/httpapi/routes.go:697`（升级前）、`:706`（升级后）；`ComputePowerFor` 在 `:701`、`:710`。

**现象**：`upgradeSkill` 为算 `power_before` / `power_after`，在 `UpgradeSkill`（`:702`）前后各调一次 `LoadMeProfile`。每次 `LoadMeProfile` 内部含 `loadBuildParts`（5 表 batch + 关卡摘要 + 评分，见 `build_parts.go:100-176`、`service.go:1608-1615`）。即一次升级读两遍完整构筑。

**代价量级**：每次升级约多 1 套完整构筑读（1 次 5 表 batch + 关卡摘要 + computeRating）。技能升级非高频，量级中低。

**修法草案**：稳妥做法是复用两次的关卡摘要（传 gen），只对构筑部分二次加载；激进做法是在 `beforeBuild` 副本上按被升级技能 level+1 增量重算 `power_after`，免去第二次加载——但须保证与 `computeRating` 权威口径逐位一致。

**风险**：手工增量重算 power 易与 `computeRating` 真实口径漂移，可能给玩家展示错误的 `power_after`；升级若连带其它状态变化，增量假设失效。故推荐前者。

**验证方式**：对同一账号升级前后分别取新旧口径 `power_after`，加 golden 测试覆盖各技能/等级，断言逐位相等后再落地。

---

## 前两轮修复核查（是否引入回归）

逐项读当前代码确认，结论：**未发现前两轮修复引入的新问题**；但发现一处修复**遗漏**（列在 #1）。

- 埋点批量（`telemetry.go:78-129`）：已改 `SendBatch`，2N→1 往返；DAU `EXISTS` 仍在 batch 内逐条执行，顺序语义注释完整 — 无回归。
- 关卡缓存锁外加载（`level_authority.go:147-209`）：`c.load(ctx)` 确在 `mu` 外（`:193-194`），`loading` channel 防并发重复查库 — 无回归。
- 邮件读路径写放大（`mail.go:91-110`）：3 条写（两封周期邮件 + 日状态）已压成 1 条数据修改 CTE — 无回归。
- 配置版本记忆化 + `/config` 字节缓存（`service.go:1621-1657`、`1736-1807`）：`configMemo` 按关卡代次 gen、`configJSON` 按 (version, requireLogin) 缓存，命中路径无全量 marshal。`buildConfigJSONParts` 里 `cfg.RequireLogin = requireLogin`（`:1738`）改的是 `gameConfig` 返回的**浅拷贝的值字段**，不触碰共享 slice，不污染缓存 — 无回归。
- 熔断锁外查询（`recompute_gate.go:370-401`）：`checkBreaker` 确在 `mu` 外（`:385-386`），`breakerChecking` 去重并发查询 — 无回归。补充更正第二轮口径：熔断并非「每次结算查库」——`recomputeVerdict(ScopeEngine)` 只在 `recomputeEngine` 判定**不符后**才调用（`recompute_engine.go:128-143`），实际频率远低于第二轮描述的「每次结算」。
- 批量建码（t2）：100 码 300→1 往返，`ON CONFLICT DO NOTHING` + 换码补齐保留失败语义 — 无回归。
- **遗漏（非回归）**：第 12 轮「验真统计两阶段」只改了 `AdminListUsers`，未同步 `AdminUserDetail`（见 #1），造成列表 O(页大小) 而详情 O(全表) 的不一致。

## 非 Top5 观察（价值较低，供后续排期）

- `AdminExportUsers`（`stats.go:703-712`）：导出子查询对 `replay_verifications⋈battle_records` 无条件全表 `GROUP BY`。因「全量快照」语义此聚合基本必要，但 append-only 增长 + 10 万行上限值得监控，可复用 #2 的索引改善 join 侧。
- adminapi 各列表的 `COUNT + ILIKE`（`adminapi.go:456`、`:900`、`:951`、`:1555`、`:1851`）：与 #3 同型；`owner_id / user_id` 有索引，但 OR 一侧的 ILIKE 会破坏索引选择。
- `settleAgg.record`（`settle_timing.go:134-150`）：每次结算一次 Lock 做固定 `SettleSegmentNames` 次整数累加，临界区极短，**不是**热点，无需改原子化。

## 实测证据附录

- `EXPLAIN`（详情页验真子查询，测试库空表）：
  `Nested Loop Left Join → Index Only Scan using users_pkey (u) + GroupAggregate → Nested Loop → Seq Scan on replay_verifications + Seq Scan on battle_records (Filter: user_id = 1)` — 证明子查询无 WHERE 限制、全表扫 + 全表 GROUP BY 的计划形状。
- `EXPLAIN`（`nickname ILIKE`，keyword 空）：
  `Limit → Index Scan Backward using users_pkey on users (cost=0.27..34.68 rows=427)` — 空关键词经 `$1=''` 短路走主键；关键词非空时前导通配 ILIKE 无 btree 可用。
- 表规模实测：`users=427`，`battle_records / replay_verifications / settle_recomputes / client_events / user_tasks = 0`。因此本轮所有「随量线性增长 / N 万行」结论为**结构性推算**，非大数据量实测耗时；落地前建议在预发用百万级样本复测 #1/#3。
