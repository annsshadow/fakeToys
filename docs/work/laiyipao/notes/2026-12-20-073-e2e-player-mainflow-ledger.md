# t590 — e2e-live 玩家主流程端到端（真实 HTTP + 真实 DB）

- 任务：t590（attempt 2，id `1840d96e-7550-4405-86ce-0760371a44cf`）
- 范围：`laiyipao/server/internal/httpapi/routes_e2e_player_mainflow_test.go`（新增）、本 note
- 结论：**新增一条真跑的玩家主流程端到端用例**，把建号→开战→结算→奖励到账→领日常任务→升级技能串成真实 HTTP + 真实 DB 闭环，逐步断言响应与库内最终状态一致（不只断言 200）。未发现产品缺陷。

## 为什么做

`routes_e2e_test.go` 已有大量分端点用例（钱包/开战/结算/任务/升级各自独立），能保证单个 handler 正确，却抓不到跨端点的账目断裂：
- 开战扣了体力但结算没发币；
- 领奖响应说给了 500 但库里没加；
- 结算响应 wallet 与战报存档 loot 对不上。

这些恰是玩家主流程最易坏、又最难被发现的地方。本用例按「响应 ↔ DB 增量 ↔ 端到端守恒」三层断言把它钉死。

## 实现

新文件 `laiyipao/server/internal/httpapi/routes_e2e_player_mainflow_test.go`，函数 `TestE2EPlayerMainFlowLedger`，复用现有 `e2e` 夹具（`newE2E`/`newPlayer`/`get`/`post`/`exec`/`scalarInt`/`num`/`settleBody`/`taskFixtureDay`），不重复定义。

链路与断言（每步都对齐响应与 DB）：

| 步骤 | 操作 | 断言 |
|---|---|---|
| 0 建号 | `GET /wallet/` | coin=2000（initNewUserTx 初值）且响应 = DB；`total_battles=0` |
| 1 开战 | `POST /battle/token` level=1 | token_id>0 且落库（id/user/level）；energy 扣 `levels.energy_cost`；coin 不变 |
| 2 结算 | `POST /battle/settle`，显式 kills=10、真哈希 | battle_id>0 且战报落库（id/user/level/token）；token 盖 `used_at`；`level_exp=50+10=60`；`total_battles=1` |
| 3 奖励到账 | 读结算响应 | `loot.coin>0`；DB coin 增量 = loot.coin；响应 `wallet.coin` = DB coin；战报存档 `loot.coin` = 响应 `loot.coin` |
| 4 领任务 | `POST /tasks/4/claim`（daily_signin） | 响应 reward.coin=500；DB coin 增量 = 500；`user_tasks.claimed_at` 落库 |
| 5 升级技能 | `POST /me/skills/1/upgrade` | 响应 level=2 且 DB level=2；DB coin 减 `CostFrom(1)`；响应 wallet.coin = DB coin |
| 守恒 | 末尾 | 最终 coin = 初始 + 战斗掉落 + 任务奖励 − 升级花费 |

状态隔离：`e.newPlayer(t, "mainflow")` 建独立游客账号（guest_token 唯一），`t.Cleanup` 级联删用户与审计日志；每用例独立玩家，不共享状态。

前置：需已 migrate + seed 的库，DSN 取 `TEST_DATABASE_URL`（连不上则沿用夹具 `t.Skipf`）。结算走 recompute enforce 档，故用 `e.settleBody` 算真哈希。daily_signin 的进度不会被结算 bump（结算只 bump kills/clears/reactions/max_stage），用例显式 `INSERT user_tasks progress=1`。

## 可证伪验证（注入反证）

为证明断言真实有效、不是「只断言 200」的空壳，做一次注入反证：

- 注入点：`internal/service/game.go:742` `level_exp = level_exp + 50 + $4` → 临时改成 `+ 0 + $4`。
- 结果：测试精确 FAIL —— `routes_e2e_player_mainflow_test.go:93: 结算后 level_exp 应 50+10=60，实际 10`，`INJECT_TEST_EXIT=1`。
- 还原：SHA256 前后均 `84C71ABDAE82F9046FDF9D308123B7F2E863B89BCFF7DFE2D1CF8F87364C6550`，`SHA_MATCH=True`，`git diff` 无 game.go 改动。
- 还原后重跑：`--- PASS` / `RETEST_EXIT=0`。

## 门禁

一次性 PG：`docker run postgres:16-alpine`（端口 55490）+ `CREATE DATABASE laiyipao` + `go run ./cmd/migrate` + `go run ./cmd/seed`（关卡100/技能42/敌人22），用完 `docker rm -f t590pg`。

| 检查 | 命令 | 结果 |
|---|---|---|
| 主流程测试 | `go test ./internal/httpapi -run '^TestE2EPlayerMainFlowLedger$' -p 1 -count=1` | PASS（0.21s），EXIT=0 |
| 还原后重跑 | 同上 | PASS（0.27s），EXIT=0 |
| 注入反证 | 改经验公式后同上 | FAIL（精确命中 L93），EXIT=1；SHA 还原一致 |
| 编译 | `go build ./...` | EXIT=0 |
| 静态检查 | `go vet ./...` | EXIT=0 |
| 格式 | `gofmt -l internal/httpapi/routes_e2e_player_mainflow_test.go` | 空输出 |
| 文档完整性 | `node scripts/check-docs-integrity.mjs` | 失效 0，EXIT=0 |

## 备注

- 未改任何产品/测试既有代码（除新增本用例文件）；未 git add/commit/push；未碰 `.local_keys`。
- `docs/work/laiyipao/notes/` 编号 072 已被 `2026-12-20-072-miniapp-second-subpackage-eval.md` 占用，本 note 顺延到 073。
- 其它防御性 `t.Skipf`（如 admin e2e 的开局/结算失败、无特定种子任务）本次未改——它们依赖特定前置数据，非本任务「主流程端到端」目标；列入后续单：若要把 e2e-live 全覆盖，可逐个补齐种子前置后转真跑。
