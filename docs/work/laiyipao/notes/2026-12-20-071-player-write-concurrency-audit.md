# 2026-12-20 玩家侧写端点并发/幂等一致性排查（t584）

- 任务：t584（attempt 2），承接 t564（只审了 admin 写端点）的缺口，把玩家侧写路径同样过一遍。
- 范围：`laiyipao/server/`、`docs/work/laiyipao/notes/`；不 git add/commit/push，不碰 `.local_keys`。
- 结论：**未发现并发/幂等缺陷**，如实交表。玩家侧 20+ 个写端点全部落在「条件写 + RowsAffected 判据 / 行锁 / 唯一约束 / 同事务」四类安全模式之一，与 t564 的 admin 侧结论一致。本任务不改产品代码与测试代码，只新增本 note。

## 判据

按任务契约的四类缺陷逐端点核对：非原子读后写、计数器读后写、先查后插无唯一约束、奖励发放无幂等。判据看的是「写入时刻是否由数据库互斥」，而不是「调用点是否恰好串行」——代码里大量注释明确区分了「前置 SELECT 在并发下无效，条件 UPDATE 才是互斥点」，这是本仓库多轮审计（R23/R101/R102 等）沉淀的口径。

## 逐端点核对表（路径:行号）

| 端点 | service（文件:行） | 互斥/幂等机制 | 判定 |
|---|---|---|---|
| 签到 POST /signin | economy.go:463 | INSERT user_sign_ins 靠 PK(user_id,sign_date)；只认 23505 报「已签到」，连接错误上抛；日界由 Go 单层决定、传日期字符串绕开 PG 时区 | 安全 |
| 离线收益 POST /me/offline-reward/claim | economy.go:741 | `SELECT ... FOR UPDATE` 锁行串行化；老用户先 INSERT ON CONFLICT DO NOTHING 再锁；coin<=0 不清零；结算与落库同一 nowFunc | 安全 |
| 兑换码 POST /redeem | economy.go:788 | redeem_usages UNIQUE(code_id,user_id) 去重 + 条件 UPDATE `used_count<max_uses AND enabled AND (expires_at IS NULL OR expires_at>now())` + RowsAffected 判据 + grantWallet refID | 安全 |
| 商城购买 POST /shop/:id/buy | economy.go:1000 / buyTx:1048 | 无 key 走 Buy（R134-B 契约缺省不去重）；有 key 走 BuyIdem（RunIdempotent，endpoint 拼 uid 隔离、fingerprint 含商品 id）；限购时 `SELECT user_wallets FOR UPDATE` 锁行串行化 + COUNT 后判上限 | 安全 |
| 开战 POST /battle/token | game.go:89 | 同事务 INSERT token RETURNING id/expires_at + grantWallet(energy) + spendToken(revive) + 标记 revived | 安全 |
| 结算 POST /battle/settle | game.go:250 | 条件 UPDATE `used_at=now() WHERE id AND user_id AND used_at IS NULL` + RowsAffected==0 拒「已结算」=幂等互斥点；进度/星级/bumpTasks/grantWallet/战报全同事务；锁序由 settle_lock_order_test.go 钉住（先任务行后钱包） | 安全 |
| 放弃 POST /battle/abandon | battleabandon.go:47 | 条件 UPDATE `used_at IS NULL` + RowsAffected 判据（另一请求已结算/放弃则拒）；同事务退体力/复活币 | 安全 |
| 验真 POST /battle/verify | verification.go:254 → compareAndRecord | recordVerification 用 INSERT ... ON CONFLICT DO NOTHING 幂等（部分唯一索引 00018） | 安全 |
| 领任务奖 POST /tasks/:id/claim | game.go:1473 | 条件 UPDATE `claimed_at=now() WHERE ... AND claimed_at IS NULL` + RowsAffected==0 拒「已领取」=互斥点；achievement 用 1970-01-01 哨兵日期防跨日重复 | 安全 |
| 专精点亮 POST /mastery/allocate | progression.go:82 | `SELECT mastery_points FOR UPDATE` 锁进度行 + EvaluateMastery + INSERT ON CONFLICT DO NOTHING | 安全 |
| 专精重铸 POST /mastery/reset | progression.go:134 | 同事务先 spendToken(mastery_reset) 再 DELETE 节点 + 审计 | 安全 |
| 洗宝石 POST /me/gems/:id/wash | gems.go:277 | `SELECT ... FOR UPDATE` 锁宝石行 + spendToken + UPDATE affixes 带 user_id | 安全 |
| 佩戴/卸下宝石 POST /me/gems/:id/equip|unequip | gems.go:391/460 | 先 `SELECT users FOR UPDATE` 玩家行串行化（R102）+ 锁宝石行/已佩戴行 + 计数<6 + 幂等（已佩戴/未佩戴直接返回） | 安全 |
| 领邮件 POST /mail/:id/claim | mail.go:161 | `SELECT ... FOR UPDATE OF m SKIP LOCKED` + INSERT mail_items ON CONFLICT DO UPDATE WHERE claimed=false + RowsAffected!=1 报错 + grantWallet | 安全 |
| 升技能 POST /me/skills/:id/upgrade | loadout.go:187 | `SELECT level FOR UPDATE` 锁技能行 + grantWallet(coin) + `UPDATE ... SET level=level+1 WHERE level<MaxLevel RETURNING level` 条件写 | 安全 |
| 熔炼 POST /me/skills/synthesize | synthesis.go:61 | 按 id 排序锁材料行防交叉死锁 + 条件 DELETE + RowsAffected!=2 拒「已被熔炼」+ ON CONFLICT DO NOTHING 发产物 | 安全 |
| 存构筑 PUT /me/loadout | loadout.go:50 | lockUserForBuildWrite 玩家行锁 + 校验后整组 DELETE/INSERT（同事务） | 安全 |
| 存装备 PUT /me/equipment | equipment.go:193 | 同事务整组替换（先全 FALSE 再 =ANY 置 TRUE）+ 拥有/同部位校验 | 安全 |
| 预设增删/设当前 | presets.go:168/224/237 | lockUserForBuildWrite 串行化上限检查与 current 置位；DeletePreset 带 user_id 的 DELETE + RowsAffected | 安全 |
| 存防线 POST /defenses/save | progression.go:715 | defenses.owner_id 唯一索引 upsert + 三条写同事务（R133 shielded_until 写后读回） | 安全 |
| 挑战防线 POST /defenses/:id/challenge | progression.go:964 | lockChallengeStateOrdered 固定序预锁（防 40P01 对向死锁）+ 钱包按 user_id 升序 FOR UPDATE + 每日次数上限 | 安全 |
| 游客建号 POST /auth/guest | service.go:468 | INSERT users ON CONFLICT(guest_token) DO UPDATE + 同事务 initNewUserTx | 安全 |
| 游客转正 POST /me/upgrade | player_account.go:151 | `UPDATE ... WHERE password_hash IS NULL` 条件写 + 部分唯一索引 idx_users_username 兜底 23505→ErrBadInput + RowsAffected==0 区分「已转正」 | 安全 |
| 改密码 POST /me/password | player_account.go:265 | 同事务改 hash + 吊销全部 refresh token（注释明确不留中间态） | 安全 |
| 埋点批量 POST /events/batch | telemetry.go:30 | 每条事件明细 CTE + 日汇总合成一条语句；client_events.event_id UNIQUE + ON CONFLICT DO NOTHING（重发不重复抬 event_count）；dau_count 用 EXISTS 同维度去重；迟到超限只落明细不动汇总 | 安全 |

## 注入反证（证明护栏可证伪，非摆设）

- 目标：去掉 `internal/service/game.go` ClaimTask 的 `AND claimed_at IS NULL`（`concurrency_test.go:239` TestConcurrentClaimTaskOnlyOnce 的守卫）。
- 手法：临时把该条件从 `task_date = $3 AND claimed_at IS NULL` 改成 `task_date = $3`，跑单条测试，finally 还原。
- 结果：测试 **FAIL** —— `concurrency_test.go:272: 并发领取任务成功 2 次，应恰好 1 次 —— 奖励被重复发放`，`INJECT_TEST_EXIT=1`。
- 还原：SHA256 注入前后一致（`84C71ABDAE82F9046FDF9D308123B7F2E863B89BCFF7DFE2D1CF8F87364C6550`），`SHA_MATCH=True`，工作树无残留改动。
- 结论：ClaimTask 的条件写是真互斥点，去掉即重复发奖；其余同型护栏（SettleBattle/Redeem/AbandonBattle 等）同理受守卫测试覆盖。

## 验证输出

- 一次性 PG：`docker run --name t584pg postgres:16-alpine`（55484），scratchdb 自动建库；`docker rm -f t584pg` 已执行（RM_EXIT=0）。
- 定向并发/幂等测试：`go test ./internal/service -run <24 条 -p 1 -count=1>` → `ok ... 24.333s`，TEST_EXIT=0。覆盖：并发买限购/领任务/签到/结算/兑换码/挑战/存防线/钱包不透支/洗宝石/专精重铸/同账号兑换/熔炼/佩戴宝石/预设/构筑/邮件/改密码/转正/验真幂等/周任务领取/成就只领一次。
- 门禁：`go build ./...`=0；`go vet ./...`=0；`gofmt -l` 空输出；`node scripts/check-docs-integrity.mjs`=0（58 solutions，失效 0，tracked 7245，临时产物 0）。

## 后续单

无。玩家侧写端点当前无并发/幂等缺陷；Buy 的「无 key 重复提交会扣两次」是 R134-B 已记录的契约取舍（老客户端零影响，需去重走带 key 的 BuyIdem），非本轮新增问题，不改。
