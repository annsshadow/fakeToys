# 2026-12-20 066 — laiyipao admin 写端点并发一致性排查（丢更新 / TOCTOU）

## 1. 结论（先说结果）

**未发现可自然复现的并发缺陷。** 逐个核对 21 个 admin 写端点（routes.go:367–453，全部挂 `requireWritable`）后，所有端点的**业务写都在同一事务内用原子 SQL**（`UPDATE ... SET 常量/新值 WHERE id` + 可选 `RowsAffected` 判空，或 `UPDATE col=col+$n ... RETURNING`），不存在以下三类缺陷：

- 「先读后写但跨事务 / 无 FOR UPDATE / 无原子 WHERE」的丢更新；
- 先查存在再更新/删除的 TOCTOU 写错；
- 计数器/余额的读后写（都是原子增减）。

审计用的 `before` 快照无锁，但**只用于审计 detail、不参与业务写判断**，不构成并发判据。事务外的 `s.pool` 读均已核实落在只读列表/导出/单条回显方法内，没有误用的跨连接读改写。

按任务步骤 4「无缺陷 → 如实交表，不凑数」，本轮**不改产品代码**。注入反证（§4）验证的是本项目既有并发护栏的可证伪性，而非待修缺陷。

## 2. 方法与判据

与 t541/t427 同口径：只读取证 + 证据定性，不猜、不凑数。三条判据：

1. 读改写是否在同一 `s.DB.Tx` 内；审计快照是否参与写判断；
2. 「先查存在再写」是否带原子条件（`WHERE id` + `RowsAffected` 判空）或唯一约束/ON CONFLICT 兜底；
3. 计数器/余额是否为 `col = col + $n` 原子增减 + `RETURNING`，而非读后写回。

## 3. 逐端点核对表

| 端点（routes.go） | Service 方法 | 事务边界 / 写形态 | 判定 |
|---|---|---|---|
| `PUT /levels/:id` | `AdminUpdateLevel` stats.go:1501 | patch 白名单整单拒绝非法键；`UPDATE ... SET 常量` | 无缺陷 |
| `PUT /levels/:id/waves` | `AdminUpdateLevelWaves` adminapi.go:342 | 同 Tx：check exists → 读 before → DELETE waves → INSERT → `UPDATE levels SET wave_count=len(waves)` | 无缺陷 |
| `POST /levels/:id/waves/rebuild` | `AdminRebuildLevelWaves` adminapi.go:497 | 同 Tx：check → 生成 → 删后插 → `SET wave_count` | 无缺陷 |
| `POST /levels/regenerate` | `AdminRegenerateLevels` stats.go:1899 | 同 Tx：全量覆盖式 UPDATE + 删后插波次 + 审计 | 无缺陷（幂等覆盖） |
| `PUT /skills/:id` | `AdminUpdateSkill` stats.go:1756 | patch 白名单拒绝；战斗数值字段移出白名单（版本化权威源）；`SET 常量` | 无缺陷 |
| `POST /users/:id/{ban,unban}` | `AdminSetUserStatus` stats.go:782 | 同 Tx：`UPDATE users SET status/ban_reason WHERE id`（RowsAffected=0→ErrNotFound）+ 封禁吊销 refresh_tokens + 审计 | 无缺陷 |
| `POST /users/:id/grant` | `AdminGrantCurrency` stats.go:950 / `...Idem` :1036 | 事务外 `assertUserExists`（仅错误消息，grantWallet 对不存在钱包 ErrNoRows，不构成写错）；`grantWallet` 原子 CTE；幂等版 `RunIdempotent` 同事务查重/执行/记录 | 无缺陷 |
| `POST /users/:id/reset-password` | `AdminResetPlayerPassword` stats.go:900 | 事务外读 hash（仅校验，覆盖式写无丢更新）；同 Tx：改 hash + 吊销 token + 审计 | 无缺陷 |
| `POST /battles/:id/verify` | `AdminVerifyReplay` verification.go:265 → `compareAndRecord` :166 | 读不可变 battle_records；`INSERT ... ON CONFLICT DO NOTHING`（部分唯一索引 00018），有审计时同 Tx | 无缺陷（幂等） |
| `PUT /recomputes/mode` | `SetRecomputeMode` recompute_mode_setter.go:36 | `atomic.Pointer` 整体替换 gate，不回写 Cfg；`RecomputeModeState` 单次 `Load` 快照 | 无缺陷（有 race test） |
| `DELETE /defenses/:id` | `AdminDeleteDefense` adminapi.go:751 | 同 Tx：读 before → `DELETE WHERE id`（RowsAffected 判空）→ 审计 | 无缺陷 |
| `PUT /shop/:id` | `AdminUpdateShopItem` adminapi.go:1330 | patch 白名单校验；同 Tx：before → `SET 常量`；事务外 flush 缓存（可见性，非一致性） | 无缺陷 |
| `PUT /seasons/:id` | `AdminUpdateSeason` season.go:151 | 单条 `UPDATE ... COALESCE(...) WHERE id`；`uq_seasons_single_enabled` 唯一约束防并发双开 | 无缺陷 |
| `POST /announcements` | `AdminCreateAnnouncement` / `...Idem` adminapi.go:1566/1628 | `INSERT ... RETURNING` + 审计；幂等版同事务；事务外 flush 缓存 | 无缺陷 |
| `PUT /announcements/:id` | `AdminUpdateAnnouncement` adminapi.go:1665 | 同 Tx：before → `UPDATE ... published_at=CASE WHEN $4 AND published_at IS NULL THEN now() ELSE published_at END`（原子条件表达式）→ 审计 | 无缺陷 |
| `DELETE /announcements/:id` | `AdminDeleteAnnouncement` adminapi.go:1723 | 同 Tx：before → `DELETE WHERE id` → 审计 | 无缺陷 |
| `POST /redeem-codes` | `AdminCreateRedeemCode` adminapi.go:1856 | `INSERT ... RETURNING` + 审计 | 无缺陷 |
| `POST /redeem-codes/batch` | `AdminCreateRedeemCodes` / `...Idem` adminapi.go:1974/2046 | 多行 `INSERT ... ON CONFLICT(code) DO NOTHING RETURNING`（唯一冲突吞成跳过并换码补齐）+ 审计同 Tx | 无缺陷 |
| `PUT /redeem-codes/:id/enabled` | `AdminSetRedeemCodeEnabled` adminapi.go:2168 | 同 Tx：before → `SET enabled=常量 WHERE id`（RowsAffected 判空）→ 审计 | 无缺陷 |
| `PUT /redeem-codes/:id` | `AdminUpdateRedeemCode` adminapi.go:2223 | 同 Tx：before → `UPDATE ... WHERE id AND used_count<=$3`（护栏）→ 审计 | 无缺陷 |

补充：`grantWallet`（service.go:1037）为原子 CTE：`WITH upd AS (UPDATE user_wallets SET col=col+$2 ... RETURNING col) INSERT INTO wallet_flows SELECT ... FROM upd RETURNING balance` —— 一条语句完成改余额 + 记流水，无读后写。玩家侧 `Redeem` 的条件写（economy.go:832-834）在 `WHERE` 里重判 `used_count < max_uses AND enabled AND (expires_at IS NULL OR expires_at > now())`，让「停用/到期」对在途兑换也生效（见 §4）。

## 4. 注入反证（证明检测手段有效，非摆设）

无产品缺陷可修，按 t541 note 058 / t549 note 061 先例，注入改为**验证既有并发护栏可证伪**。

**目标**：`economy.go:833` 兑换条件写的 `AND enabled` 护栏；守卫测试 `admin_redeem_enabled_test.go:74` `TestRedeemHonorsConcurrentDisable` —— 用 AFTER INSERT 触发器在两条语句之间把码停用，模拟「SELECT 之后运营停用」的竞态，断言在途兑换失败并整笔回滚。

**注入**：临时把 `WHERE id = $1 AND used_count < max_uses AND enabled` 改为 `WHERE id = $1 AND used_count < max_uses`（去掉 enabled 重判，模拟旧谓词）。

```
--- FAIL: TestRedeemHonorsConcurrentDisable (4.32s)
    admin_redeem_enabled_test.go:103: 在途停用后兑换应失败（ErrBadInput），实际 <nil>
FAIL    github.com/laiyipao/server/internal/service  13.403s
INJECT_TEST_EXIT=1
```

**还原**：注入前后 economy.go SHA256 均为
`53E985A6107BED294B758BAB020DEDAF91B47C1B4DB9A6FF09BCCF60AEFBDAA6`（`SHA_MATCH=True`），`git diff` 中无 economy.go。→ 护栏确实能抓在途停用；还原字节级一致。

## 5. 门禁与测试

| 项 | 命令 | 结果 |
|---|---|---|
| 构建 | `go build ./...` | EXIT=0 |
| 静态检查 | `go vet ./...` | EXIT=0 |
| 格式 | `gofmt -l internal/service internal/httpapi` | 空输出，EXIT=0 |
| 并发/幂等定向（一次性 PG16） | `go test ./internal/service -run '^(TestR86IdempotencyProbe\|TestRunIdempotentRaceRetryRejectsDifferentHash\|TestAdminGrantCurrencyIdemReplayCreditsOnce\|TestAdminCreateAnnouncementIdemReplayCreatesOnce\|TestAdminCreateRedeemCodesIdemReplayCreatesOnce\|TestVerificationIsIdempotent\|TestRedeemHonorsConcurrentDisable\|TestSetRecomputeModeConcurrentWithStateReads\|TestConcurrentRedeemRespectsMaxUses\|TestConcurrentWalletDebitNeverNegative\|TestConcurrentSettleSameTokenOnlyOnce\|TestChangePasswordConcurrentLostUpdate)$' -p 1 -count=1` | `ok 10.284s` EXIT=0 |
| 发币/重算竞态补充 | `go test ./internal/service -run 'TestSetRecomputeModeConcurrentWithStateReads\|TestIdem\|TestAdminGrant\|TestEnergyPacing' -p 1 -count=1 -v` | `ok` EXIT=0 |

环境：一次性容器 `t564pg`（`postgres:16-alpine`，端口 55473，避开并行任务端口），`CREATE DATABASE laiyipao` + `go run ./cmd/migrate`（42 迁移）+ `go run ./cmd/seed`（关卡 100 / 技能 42 / 敌人 22 …），`TEST_DATABASE_URL` 同值传入。**用完已 `docker rm -f t564pg`（EXIT=0）**。

## 6. 备注

- 全量 go test 必须 `-p 1`（t520 已定：多包并行共享 PG 出 40P01 deadlock）；本轮定向测试同样按 `-p 1`。
- 本轮未改任何产品/测试代码；工作树中其它 diff 为并行 teammate 的改动，与本任务无关。
- 未 git add / commit / push，未触碰 `.local.keys`。
