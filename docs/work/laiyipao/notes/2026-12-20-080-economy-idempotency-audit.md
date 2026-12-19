# t624 — 经济操作幂等审计（服务端兜底）

日期：2026-12-20
范围：`laiyipao/server/internal/service/`（实际 `internal/service/`）、`docs/work/laiyipao/notes/`
配套：miniapp t620（客户端防重复提交）；本任务是服务端兜底——即便客户端重复提交，服务端也必须只生效一次。

## 目标与判据

枚举所有写经济的 handler，逐个判断「同一请求重放两次/并发两次是否只生效一次」的守卫，
对**已有幂等但缺并发测试钉住**的操作补证伪测试，对**真缺陷**做 RED→GREEN 修复。

判据不是「成功数 == 1」——多数发奖操作在无收益时返回 `{coin:0}` 而不报错，
所有调用都「成功」。真正的判据是**钱包增量恰好等于一次奖励，且流水只记一条**。
这是能捕获双发的证伪点。

## 一、枚举与逐项判定

路由入口（`internal/httpapi/routes.go`）：

| 操作 | 路由 | 服务方法 | 幂等守卫 | 已有并发测试 |
|---|---|---|---|---|
| 签到 | `POST /signin` | `SignIn` | 唯一索引 `(user_id, biz_date)` + 条件写 | `TestConcurrentSignInOnlyOnce` |
| 兑换码 | `POST /redeem` | `Redeem` | `UPDATE ... WHERE used_count<max_uses AND enabled` + RowsAffected | `TestConcurrentRedeemSameAccountOnlyOnce` / `...RespectsMaxUses` |
| 购买 | `POST /shop/:id/buy` | `Buy` | `FOR UPDATE` 锁每日计数 + 钱包条件扣 | `TestConcurrentBuyRespectsDailyLimit` / `TestConcurrentWalletDebitNeverNegative` |
| 领任务奖励 | `POST /tasks/:id/claim` | `ClaimTask` | `UPDATE ... WHERE claimed_at IS NULL` + RowsAffected | `TestConcurrentClaimTaskOnlyOnce` / weekly_task_concurrency |
| 战斗结算 | `POST /battle/settle` | `Settle` | battle token 状态条件写（幂等重放） | `TestConcurrentSettleSameTokenOnlyOnce` / `TestSettleConcurrentClaimGuard` |
| 专注重置 | `POST /mastery/reset` | `ResetMastery` | 道具条件扣 + 同事务清空 | `TestConcurrentMasteryResetOnlyOnce` |
| 宝石洗练 | `POST /gems/wash` | `WashGem` | 库存条件扣 | `TestConcurrentWashGemSpendsAtMostStock` |
| 合成 | `POST /skills/synthesize` | `Synthesize` | 材料条件扣 + 唯一键 | `TestSynthesizeConcurrentSameMaterialsOnlyOneWins` |
| **邮件领取** | `POST /mail/:id/claim` | `ClaimMail` | ① `FOR UPDATE OF m SKIP LOCKED` ② `ON CONFLICT DO UPDATE ... WHERE claimed=false` + RowsAffected | **本任务新增** |
| **挂机收益** | `POST /me/offline-reward/claim` | `ClaimOfflineReward` | `SELECT last_claim_at ... FOR UPDATE` 行锁 | **本任务新增** |
| 技能升级 | — | `UpgradeSkill` | `FOR UPDATE` 锁技能行 + `UPDATE ... AND level<$3` 二次保险 | 无并发测试（守卫完整，见下） |
| 专精节点 | `POST /mastery/allocate` | `AllocateMastery` | `FOR UPDATE` 锁进度 + `EvaluateMastery` 校验 + `ON CONFLICT (user_id,node_id) DO NOTHING` | 无并发测试（守卫完整，见下） |

前 8 类已有并发测试覆盖；后 4 类代码有守卫但缺钉住测试。本任务补后 4 类中双发风险最高的两个（邮件、挂机），
另两个（技能升级、专精节点）经读码判定守卫完整，记于下节，不强行造测试凑数。

## 二、守卫细节（读码判定）

### ClaimMail（`internal/service/mail.go:161-211`）

```sql
-- 第一层：锁定未领取行，并发下第二个事务 SKIP LOCKED 跳过 → ErrNoRows → ErrBadInput
SELECT m.reward_json FROM mailboxes m
LEFT JOIN mail_items i ON i.mailbox_id=m.id AND i.user_id=m.user_id
WHERE m.id=$1 AND m.user_id=$2 AND COALESCE(i.claimed,false)=false
FOR UPDATE OF m SKIP LOCKED;
-- 第二层：唯一键冲突时只在 claimed=false 时置位，RowsAffected()!=1 → ErrBadInput
INSERT INTO mail_items (mailbox_id,user_id,claimed,claimed_at) VALUES ($1,$2,true,now())
ON CONFLICT (mailbox_id,user_id) DO UPDATE SET claimed=true,claimed_at=now()
WHERE mail_items.claimed=false;
```

两层守卫，且发奖 `grantWallet` 在**同一事务**内，回滚保证「领取状态」与「发奖」原子。

### ClaimOfflineReward（`internal/service/economy.go:741-785`）

```sql
SELECT last_claim_at FROM offline_rewards WHERE user_id = $1 FOR UPDATE;
```

单把行锁把同一用户的领取串行化；结算与落库用**同一个** `nowFunc()` 时刻（`economy.go:764`），
避免两钟偏差把 `last_claim_at` 推到未来吞掉挂机时长。无锁时并发事务都读到旧 `last_claim_at`，
各自算出同一笔 coin 并重复发放 —— 这是本任务注入反证的目标。

### UpgradeSkill / AllocateMastery（判定：守卫完整，不改）

- `UpgradeSkill`（`internal/service/loadout.go:187-229`）：事务内 `FOR UPDATE` 锁技能行，
  更新带 `AND level < $3` 二次保险，重复升级不叠加。
- `AllocateMastery`（`internal/service/progression.go:82-114`）：`FOR UPDATE` 锁 `user_progress`，
  `EvaluateMastery` 校验收费点数，插入 `ON CONFLICT (user_id,node_id) DO NOTHING`，
  已点亮节点返回 `ErrForbidden`。三层守卫，无双发风险。

## 三、新增测试（`internal/service/economy_idempotency_audit_test.go`）

两个测试都用 `runParallel(20, ...)` + `mustOverlap` 断言真并发（峰值同时在飞 20），
确保「只生效一次」不是串行下的假绿。

### TestConcurrentClaimMailGrantsOnce

造一封 `onetime` 邮件 `reward_json={"coin":1000}`，20 并发领取。断言：
- 成功数恰好 1，其余返回 `ErrBadInput`（非 5xx）；
- 钱包增量恰好 1000；
- `wallet_flows` 中 `reason='mail_claim'` 流水恰好 1 条；
- `mail_items.claimed=true` 状态行恰好 1 行。

### TestConcurrentClaimOfflineRewardGrantsOnce

把 `last_claim_at` 设为 2 小时前（可领 1200 coin），20 并发领取。断言：
- 所有调用不报错；
- 各次 `reward["coin"]` 累计恰好 1200（`atomic.AddInt64`）；
- 钱包增量恰好 1200；
- `wallet_flows` 中 `reason='offline_reward'` 流水恰好 1 条。

## 四、测试输出

### 正常（守卫生效）

```
=== RUN   TestConcurrentClaimMailGrantsOnce
    并发窗口：20 个 worker，峰值同时在飞 20
    20 并发领取同一封邮件：成功 1，钱包 +1000，流水 1 条
--- PASS
=== RUN   TestConcurrentClaimOfflineRewardGrantsOnce
    并发窗口：20 个 worker，峰值同时在飞 20
    20 并发领取挂机收益：累计发放 1200，钱包 +1200，流水 1 条
--- PASS
ok  github.com/laiyipao/server/internal/service  3.105s
```

### 注入反证（去掉 `FOR UPDATE`）

临时把 `economy.go:746` 的 `SELECT last_claim_at FROM offline_rewards WHERE user_id = $1 FOR UPDATE`
改成去掉 `FOR UPDATE`，重跑：

```
=== RUN   TestConcurrentClaimOfflineRewardGrantsOnce
    并发窗口：20 个 worker，峰值同时在飞 20
    并发领取累计发放 4800，期望恰好 1200（只发一次）
    钱包增加 4800，期望 1200（不得双发）
    offline_reward 流水 4 条，期望 1
--- FAIL
FAIL  github.com/laiyipao/server/internal/service  2.706s
```

去掉行锁后并发事务读到旧值，累计发放 4800（4×1200）、流水 4 条 —— 测试精确捕获双发。
还原后 SHA256 前后一致：`53E985A6107BED294B758BAB020DEDAF91B47C1B4DB9A6FF09BCCF60AEFBDAA6`
（`SHA_MATCH=True`，`git diff` 无 `economy.go`），证明反证可复现且改动已完全还原。

## 五、门禁

| 项 | 结果 |
|---|---|
| `gofmt -l`（新增测试 + economy.go） | 空输出 |
| `go build ./...` | EXIT=0 |
| `go vet ./...` | EXIT=0 |
| `go test -p 1 -count=1 ./internal/service/ -run '<13 个并发测试>'`（新增 2 + 已有 11） | ok，4.948s，EXIT=0 |
| `go test -p 1 -count=1 -timeout 1800s ./internal/service/`（全包） | ok，876.915s，EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（58 solutions / 0 失效） |

全包说明：service 包有大量 `openScratchService` 用例，每个都建一次性库 + 迁移 + 种子，
`-v` 模式下 900s 超时（堆栈停在 `TestTasksServedFromCache → openScratchService → seeder.seedLevels`，
是耗时问题而非断言失败；本任务新增的两个用例用共用库 3.1s 即跑完）。
t604 基线（`docs/work/laiyipao/notes/2026-12-20-077-service-domain-skip-triage.md`）记录全包
`FAIL=0 SKIP=11`。用 `-timeout 1800s` 不带 `-v` 重跑全包 **ok 876.915s EXIT=0**，确认超时纯粹是
`-v` 输出开销，非断言失败。注：本任务新增的两个用例用共用库，耗时占比可忽略。

测试环境：一次性容器 `postgres:16-alpine`（回环 55495，用完删除）。
`TestMain` 自动建一次性共用库并迁移+种子，注入反证复用同一容器。

## 六、结论

- 8 类经济写操作已有并发测试钉住；4 类有守卫但缺测试，本任务补最高价值的 2 类（邮件、挂机）。
- **未发现真缺陷**：所有枚举到的经济写操作都有唯一键 / 条件写 / 行锁 / 幂等键保证「重放只生效一次」。
- 注入反证证明新增测试能捕获守卫缺失（去掉行锁 → 双发 → 红 → 还原 SHA 一致）。
- 技能升级、专精节点守卫完整，读码判定记录如上，未造冗余测试。

## 七、后续单（可选，非本任务范围）

- 若要求「每个经济写操作都有并发测试」全覆盖，可补 `UpgradeSkill` / `AllocateMastery`
  的并发测试（需先摸清专精树 seed 与 `EvaluateMastery` 先决条件，成本较高）。
- 本任务未改产品代码，仅新增测试文件与本篇 note。
