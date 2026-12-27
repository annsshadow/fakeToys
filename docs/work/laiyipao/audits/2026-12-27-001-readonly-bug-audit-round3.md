# laiyipao 第三轮只读 Bug 审计（问题记录 + 解决方案参考）

- **审计方式**：只读。未修改任何源码，未运行任何写操作。
- **审计范围**：`laiyipao/server/internal/service`（核心游戏/经济/任务/验真/缓存逻辑）与 `laiyipao/server/internal/httpapi`（HTTP 处理器与中间件）。
- **说明**：本文件每条记录含「编号 / 严重级别 / 文件:行号 / 现象 / 期望行为 / 根因 / 解决方案参考 / 回归建议」，供后续独立 issue 提交。已排除与既有 issue 重复的项（#480 int32 窄化、#481 deploy 文档矛盾、#482 claimTask 下界）。

---

## LAI-3-01（严重）me 处理器自建 goroutine 的 panic 不被 recoverPanic 捕获，会打挂整个进程

- **严重级别**：严重（进程级）
- **文件**：`laiyipao/server/internal/httpapi/routes.go:556-600`（goroutine 在 576-584）
- **现象**：`me` 处理器用 `sync.WaitGroup` 起了两个 goroutine，分别调用 `s.Svc.LoadMeProfile(ctx, userID)` 与 `s.Svc.MyAccount(ctx, userID)`。这两个调用**没有 recover**。任一服务层函数 panic 时，panic 发生在**该 goroutine** 内，`recoverPanic()` 中间件只兜住处理器自身调用栈上的 panic，无法捕获其它 goroutine 的 panic；goroutine panic 会直接终止整个进程，导致所有在线请求一起失败、需要重启。
- **期望行为**：单次 `/me` 请求的服务层异常不应打挂进程；应在该 goroutine 内兜底，把 panic 转为该请求的错误响应。
- **根因**：`routes.go:576-579` 与 `routes.go:580-584` 的 goroutine 体内没有 `defer recover()`。全局中间件 `middleware.go:399 recoverPanic` 的作用域是处理器调用栈，跨 goroutine 无效（Go 的 recover 只能捕获同一 goroutine 的 panic）。
- **解决方案参考**：在每个 goroutine 体首部加 `defer func(){ if r:=recover(); r!=nil { 记录日志；把错误写入 errProf/errAcct 等变量 } }()`，或将两路并发改为带 recover 的辅助封装（如 safeGo(ctx, func() error{...}, &errAcct)）。注意 wg.Done() 由既有 `defer wg.Done()` 保证仍会执行。
- **回归建议**：新增测试注入一个在 LoadMeProfile 内 panic 的假服务，断言 `/me` 返回 5xx 且进程存活、其他路由仍可用；对照 `TestRecoverPanicDoesNotKillProcess` 的既有中间件测试扩展。

---

## LAI-3-02（中）applyProgress 的 mastery_points 用 Postgres ::int（int32）转换，高经验值溢出

- **严重级别**：中
- **文件**：`laiyipao/server/internal/service/game.go:847`
- **现象**：`mastery_points = 3 + FLOOR((level_exp + 50 + $4) / 1000)::int`。Postgres int 为 int32，当 level_exp 极大时 FLOOR 结果超出 int32 范围，::int 溢出并报错，导致该局结算整体失败（或写入错误值）。
- **期望行为**：mastery_points 应等于 `3 + FLOOR((level_exp + 50 + kills)/1000)`，不受 int32 范围限制。
- **根因**：SQL 里对 FLOOR 结果强转 ::int（int32），而 level_exp 是 bigint；kills（$4）同样来自玩家输入的整型。类型收窄在超界时非法。
- **解决方案参考**：将 ::int 改为 ::bigint，并确认 user_progress.mastery_points 列类型为 bigint（如为 int 需配套迁移）；或改为在 Go 侧以 int64 计算后写回。
- **回归建议**：构造 level_exp 接近 int32 上界（约 2.1e9）的用户结算一局，验证 mastery_points 为正且与公式一致；扩展 applyProgress 单测的边界用例。

---

## LAI-3-03（中）ttlCache.getOrLoad 等待者阻塞在 <-call.done，忽略调用方 ctx 取消

- **严重级别**：中
- **文件**：`laiyipao/server/internal/service/ttlcache.go:164-169`
- **现象**：缓存未命中且已有 in-flight 加载时，后续请求在 `<-call.done` 上阻塞，无法响应 ctx 取消。loader 最长运行 cacheLoadTimeout（30s），期间所有等待者挂起，客户端断连也无法提前释放。
- **期望行为**：等待者应在 ctx 取消时立即返回错误，不继续阻塞到 loader 完成。
- **根因**：`call := c.inflight; c.mu.Unlock(); <-call.done; return call.val, call.err` 没有 select ctx.Done() 分支，等待者完全依赖 loader 完成。
- **解决方案参考**：改为 `select { case <-call.done: return call.val, call.err; case <-ctx.Done(): return zero, ctx.Err() }`。注意 singleflight 语义下 loader 仍会继续，但等待者不再阻塞。
- **回归建议**：构造 ctx 在 loader 运行期间被取消的场景，验证 getOrLoad 立即返回 ctx.Err()，且 loader 完成后缓存仍正确落库。

---

## LAI-3-04（中）compareAndRecord 接受空 actualHash，库中 replay_hash 为空时 matched=true

- **严重级别**：中
- **文件**：`laiyipao/server/internal/service/verification.go:171-182, 224`（compareAndRecord）
- **现象**：校验只检查 len(actualHash) > maxVerifyHashLen(64)，不检查空值。`battle_records.replay_hash` 为 TEXT NOT NULL DEFAULT ''，当库中 replay_hash 为空串时，提交空的 actual_hash 会得到 matched = 空串等于空串 = true，被误判为验真通过。
- **期望行为**：空 actual_hash 应被拒绝，或至少不与空 expected 匹配；验真必须要求非空哈希。
- **根因**：`r.Matched = r.Expected == actualHash`（verification.go:224）在两者均为空串时成立，而空串通过唯一的长度上界校验。
- **解决方案参考**：在 compareAndRecord 入口增加空值校验（if actualHash == 空串 则返回 ErrBadInput），或在计算 matched 时要求 actualHash 非空。
- **回归建议**：对 replay_hash 为空的战报提交空 actual_hash，断言返回 ErrBadInput；提交非空 actual_hash 时 matched=false。

---

## LAI-3-05（低）SettleBattle / StartBattle 使用 time.Now() 而非 nowFunc()，破坏可注入时钟

- **严重级别**：低
- **文件**：`laiyipao/server/internal/service/game.go:119, 307`
- **现象**：第 119 行 `expires := time.Now().Add(s.Cfg().BattleTokenTTL)`、第 307 行 `now := time.Now()` 直接取系统时钟，而同文件其它路径（bumpTasks、LoadTasks、签到、商城等）统一走 nowFunc()。测试无法冻结时间验证过期边界，且各路径当前时刻口径不统一。
- **期望行为**：所有决定当前时刻的路径统一走 nowFunc()，使测试可注入固定时钟。
- **根因**：game.go:119/307 直接调用 time.Now()；nowFunc 定义为 game.go:1762 var nowFunc = time.Now，是服务端当前时间的唯一来源，R92 也要求日界/有效期路径走 nowFunc。
- **解决方案参考**：将两处 time.Now() 替换为 nowFunc()，保持 expires/now 语义不变。
- **回归建议**：注入固定 nowFunc，验证 StartBattle 的 expires_at 与 SettleBattle 的有效期判断使用注入时刻；扩展 challenge_day_boundary 等时钟测试。

---

## LAI-3-06（低）recomputeEngine 中 DurationMs 由 int64 收窄为 int

- **严重级别**：低
- **文件**：`laiyipao/server/internal/service/game.go:805`
- **现象**：`in.DurationMs = int(verified.DurationMs)` 把 int64 收窄为 int 再赋给 domain.SettleInput.DurationMs，在 32 位平台或极端值下可能溢出。
- **期望行为**：DurationMs 保持 int64 类型，或在转换前显式边界检查。
- **根因**：domain.SettleInput.DurationMs 为 int，verified.DurationMs 为 int64，直接转换存在类型收窄。
- **解决方案参考**：将 domain.SettleInput.DurationMs 改为 int64（需同步 domain 层与调用方），或在转换前检查 verified.DurationMs <= math.MaxInt。
- **回归建议**：构造 DurationMs 超过 int32 上界的单测，验证不溢出；现有 TestReplayStatsMismatches* 可扩展。

---

## LAI-3-07（低）offlineRewardFor 用浮点运算计算金币，存在精度丢失

- **严重级别**：低
- **文件**：`laiyipao/server/internal/service/economy.go:694`
- **现象**：`coin = int64(elapsed.Seconds() * float64(rate) / float64(time.Hour/time.Second))` 用浮点乘除再截断。长时间挂机或非整除时产生精度丢失，玩家少拿或错拿金币。
- **期望行为**：金币计算应使用整数运算（累计秒数 × rate / 3600），避免浮点误差。
- **根因**：elapsed.Seconds() 返回 float64，浮点乘除累积误差后再 int64 截断。
- **解决方案参考**：改为整数运算：total := int64(elapsed.Seconds()); coin = total * int64(rate) / 3600（注意溢出与整除截断口径，与既有实现的取整方式对齐）。
- **回归建议**：构造非整除的 elapsed（如 3661 秒、rate=100），验证金币与整数公式一致；扩展 offline_reward 测试。

---

## LAI-3-08（低）applyProgress 中 oldExp = newExp - (50 + kills) 可能下溢

- **严重级别**：低
- **文件**：`laiyipao/server/internal/service/game.go:879`
- **现象**：`oldExp := newExp - (50 + kills)`，当 kills 为负或极大值时 oldExp 下溢，导致跨级判断 `newExp/divisor > oldExp/divisor` 错误，可能错误触发或跳过技能/装备解锁。
- **期望行为**：oldExp 计算应做有符号安全运算，或在 kills 非法时提前返回错误。
- **根因**：kills 来自 domain.SettleInput（int 转 int64），若验证层未严格限制其范围，`- (50 + kills)` 可下溢。
- **解决方案参考**：在 applyProgress 入口校验 kills >= 0，或使用安全减法保护，确保 oldExp 不下溢。
- **回归建议**：构造 kills 为负的 SettleInput，验证 applyProgress 返回错误或 oldExp 不下溢；扩展 applyProgress 单测。

---

## LAI-3-09（低）Leaderboard 对未知 kind 不规范化，与 MyRank 口径不一致

- **严重级别**：低
- **文件**：`laiyipao/server/internal/service/economy.go:101-112`（对照 MyRank economy.go:285-287）
- **现象**：`Leaderboard("foo")` 不规范化 kind，直接按 power 数据查询但回显原始 kind，客户端可能在 foo 标题下显示 power 数据。而 MyRank 对未知 kind 会规范化为 power。两者对同一输入的 kind 处理不一致。
- **期望行为**：Leaderboard 与 MyRank 对 kind 的规范化逻辑一致，响应里的 kind 必须与实际数据同源。
- **根因**：Leaderboard 未做 kind 规范化；MyRank（economy.go:285-287）有 `if kind != "stage" && kind != "efficiency" { kind = "power" }`。
- **解决方案参考**：在 Leaderboard 入口增加与 MyRank 相同的 kind 规范化逻辑。
- **回归建议**：调用 Leaderboard(未知 kind) 与 MyRank(未知 kind)，验证两者 kind 均为 power 且数据一致。

---

## LAI-3-10（低）ttlCache.get 在时钟回拨时返回过期缓存

- **严重级别**：低
- **文件**：`laiyipao/server/internal/service/ttlcache.go:101`
- **现象**：`if !c.ok || now.Sub(c.at) >= ttl`。当系统时钟回拨（now < c.at）时 now.Sub(c.at) 为负，>= ttl 恒为 false，get 返回过期缓存值，TTL 失效。
- **期望行为**：时钟回拨时应视为缓存过期，重新加载。
- **根因**：缺少对负时长的显式处理。
- **解决方案参考**：改为 `if !c.ok || now.Before(c.at) || now.Sub(c.at) >= ttl`，当时钟回拨时视为过期。
- **回归建议**：模拟 now < c.at 场景，验证 get 返回 false（未命中）。

---

## LAI-3-11（中）burn_cloud 持续火区每 tick 伤害只有设计值的一半

- **严重级别**：中（跨端一致、会静默改变战斗数值）
- **文件**：laiyipao/server/internal/domain/engine_combat.go:92-94, 862-868, 884（对照 miniapp/src/game/engine.ts:2059）
- **现象**：burn_cloud 反应的持续火区，注释声明「每秒造成该次 reactionDamage 的 50%，持续 4 秒」，总伤害应为 2×reactionDmg，实际总伤害只有 1×reactionDmg（一半）。
- **期望行为**：4 秒内累计伤害等于 2×reactionDmg。
- **根因**：BurnCloudDpsPermille=500、TickMs=50；burnCloudTickPermille = BurnCloudDpsPermille * TickMs / 1000 = 25，但 tick 伤害应直接按 TickMs/1000 = 50‰ 折算（burnCloudTickPermille 应为 TickMs）。triggerBurnCloud 中 Dps = reactionDmg*500/1000 = reactionDmg/2，updateBurnClouds 中 tickDamage = Dps*25/1000 = reactionDmg/80，80 tick（4000ms/50ms）合计恰好 reactionDmg，为设计值的一半。TS 侧 engine.ts:2059 的 tickBase = (BURN_CLOUD_DPS_PERMILLE*TICK_MS)/1000 = 25 同样错误，两端一致，I-6 哈希不失配，属一致性实现错误，跨端契约测试抓不到。
- **解决方案参考**：Go 侧将 burnCloudTickPermille 改为 TickMs（即 50），TS 侧 tickBase 改为 BigInt(TICK_MS)；两端同步修改并更新 burn_cloud 契约向量。
- **回归建议**：断言固定 reactionDmg 下 80 tick 累计伤害 == 2×reactionDmg；补跨端 burn_cloud 契约向量。

---

## LAI-3-12（中）多个管理端点解析路径 id 后只查 err、漏查 id<1，负值/零值透传到 service

- **严重级别**：中
- **文件**：laiyipao/server/internal/httpapi/handlers_admin.go:78, 495, 543, 556, 624, 876, 1071
- **现象**：这些端点用 strconv.ParseInt(c.Params("id"), 10, 64) 解析后只判 if err != nil，未判 id < 1。负数或 0 的 id 原样传入 service（AdminSetUserStatus、AdminGrantCurrency、AdminResetPlayerPassword、AdminBattleDetail、AdminUpdateSeason、ChallengeDefense），而同文件 adminUserDetail(:467)、adminExportUserFlows(:481)、adminVerifyBattle(:905)、adminDeleteDefense(:1038) 均写 if err != nil || id < 1。同为非法 id，部分端点返回 400、另一些透传到 service 得到 404/500，行为不一致。
- **期望行为**：所有管理端点对路径 id 的下界校验口径一致，id<1 一律返回 400 CodeBadInput。
- **根因**：challengeDefense(:78)、adminBanUser(:495)、adminUnbanUser(:543)、adminGrantUser(:556)、adminResetPlayerPassword(:624)、adminBattleDetail(:876)、adminUpdateSeason(:1071) 只写 if err != nil，而同文件已存在统一入口 parseAdminPathID（:34，内部已含 id < 1 || id > math.MaxInt32）。
- **解决方案参考**：统一改用已有 parseAdminPathID(c.Params("id"), "<语义名>")，或在这些端点补上 || id < 1。注意 adminUpdateLevelWaves/adminUpdateLevel 的 100 上界属关卡特有约束，保持原样。
- **回归建议**：为每个受影响端点补负数/0/超 int32 的请求断言返回 400 CodeBadInput；加文本守卫测试，扫描 handlers_admin.go 中所有 ParseInt(...Params("id")...) 后必须紧跟 id < 1。

---

## LAI-3-13（低）amplify 抗性换算注释与代码语义矛盾

- **严重级别**：低（注释错误，可能诱使后人按注释改代码）
- **文件**：laiyipao/server/internal/domain/engine_combat.go:573-578（对照 miniapp/src/game/engine.ts:1707）
- **现象**：注释写「抗性是千分比，放大 10‰ 就是抗性减 100‰」，但代码执行 def.ResistPermille[el] -= en.AmplifyPermille / 10。对 superconduct（amplify=600），代码实际减 60‰，而注释字面含义是减 6000‰，注释与代码矛盾。
- **期望行为**：注释准确描述代码换算口径，两端文档同源。
- **根因**：注释把换算比例写反。代码 amplifyPermille / 10（amplify 600 → 抗性 -60‰）与 TS engine.ts:1707 的 cur - e.amplifyPermille / 10n 完全一致，功能正确，属注释错误；与 damage.go 中已记录过的同型「注释描述不存在公式」隐患同类，可能诱使后人按注释改代码造成 I-6 哈希失配。
- **解决方案参考**：改正注释为准确描述：amplifyPermille / 10 即受击伤害放大千分比 ÷ 10 作为抗性减免千分比；核对 TS 侧同一注释一并修正，保持两端文档同源。
- **回归建议**：无需改代码；补一条注释一致性检查或在 reaction 契约测试中断言 amplify 换算口径，防止注释与代码再次背离。

## LAI-3-14（低-中）R21 关卡教练 window_days 硬编码 "30"，未复用已导出的 service 常量

- **严重级别**：低-中（潜在缺陷，当前 30==30 行为正确，改常量时显现）
- **文件**：laiyipao/server/internal/httpapi/handlers_r21.go:17；对照 laiyipao/server/internal/service/level_coach.go:19-22、laiyipao/server/internal/httpapi/handlers_r20.go:17-30
- **现象**：meLevelCoach 用字符串字面量 string(vals[0]) != "30" 校验 window_days；而 service/level_coach.go:19-22 明确导出 LevelCoachWindowDaysValue（注释写明「供 httpapi 层复用窗口参数校验，避免两处硬编码漂移」）。全仓 grep 证实该常量无任何调用方，入参校验口径与服务端真实窗口脱钩。
- **期望行为**：httpapi 层复用 service.LevelCoachWindowDaysValue，校验口径与 r20 一致，避免两处硬编码漂移。
- **根因**：handlers_r21.go:17 直接写死字符串 "30"；对照 handlers_r20.go:17-26 的 battleEfficiencyWindowDays 先 strconv.Atoi 再与 service.BattleEfficiencyWindowDaysValue 比较（正确复用），r21 与 r20 口径明显分叉，导出的 LevelCoachWindowDaysValue 形同虚设。routes_e2e_r21_level_coach_test.go:73-83 也把 30 写死，会固化错误口径。
- **解决方案参考**：handlers_r21.go 先 strconv.Atoi 再与 service.LevelCoachWindowDaysValue 比较（可抽与 battleEfficiencyWindowDays 同形的 helper）；同步把 routes_e2e_r21_level_coach_test.go 写死的 30 改为 service.LevelCoachWindowDaysValue。
- **回归建议**：go test ./internal/httpapi/...（含 error_code_consistency_test.go:33-35 与 routes_e2e_r21_level_coach_test.go）；新增用例：window_days 取 LevelCoachWindowDaysValue 应 200、取其它值应 400，证明校验已随常量联动。


## 已排除（误报或已报，不重复提交）

- `csv_safe.go` CSV 转义：csvSafe 中和公式注入后由 encoding/csv.Writer 处理分隔符，非 bug。
- `adminuserdetail.go` ErrNotFound：已用 errors.Is(err, pgx.ErrNoRows) 转换，非 bug。
- `admin.go` AdminLogin 原子性：已用 s.DB.Tx 包裹 session INSERT 与 last_login UPDATE，非 bug。
- LIKE/ILIKE 转义：各调用点使用一致的 strings.NewReplacer 转义，非 bug。
- 管理端 SQL 拼接字段名均来自硬编码字面量，无用户输入，非注入。
- 硬编码 LIMIT 100001：系 adminExportProbeRows = adminExportMaxRows(100000)+1 的溢出探测设计，属设计而非 bug。
- claimTask 缺少 id<=0 下界校验：已由既有 issue #482 覆盖，不重复提交。
- `handlers_admin.go` adminGrantUser 的 amount/currency 无 handler 层校验：**误报**。service.AdminGrantCurrency（service/admin.go:951）已校验 amount==0、amount>MaxAdminGrantAmount、amount<-MaxAdminGrantAmount，货币白名单亦由 service 兜底（测试断言未知货币返回 ErrBadInput），handler 委托 service 校验属正常设计，非 bug。
