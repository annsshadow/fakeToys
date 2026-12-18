# 体力节奏对照表：EnergyCost × 回复速率（可打局数与边界）

- 日期：2026-12-18
- 状态：只读盘点 + 边界守卫。**没有改任何数值**（数值是产品决定）。
- 来源：`docs/work/cross/research/2026-12-18-laiyipao-online-benchmark.md` 候选 3；
  `docs/projects/laiyipao/05-已知限制.md` 明说这张表不在仓库里。
- 机器判据：`laiyipao/server/internal/service/energy_pacing_test.go`（表与本文件逐格对账）。

## 1. 数据源与权威链

| 环节 | 位置 | 事实 |
|---|---|---|
| 体力回复参数 | `laiyipao/server/internal/service/service.go:1349-1350` | `walletEnergyPerInterval = 6 * time.Minute`、`walletEnergyMax = 120` |
| 体力结算 | 同文件 `LoadWallet`（`service.go:1353` 起） | 每满 6 分钟 +1，封顶 120；`energy_updated_at` 按整间隔推进（不吞余数） |
| 只读投影 | 同文件 `LoadWalletReadOnly` | 与 `LoadWallet` 同一组常数、只算不写 |
| 开战扣费 | `laiyipao/server/internal/service/game.go:125-126` | 扣 `gl.EnergyCost`，记 `battle_start` 流水 |
| 放弃返还 | `laiyipao/server/internal/service/battleabandon.go:90-95` | 全额退回 `gl.EnergyCost`，每局只退一次 |
| 通关返还 | `laiyipao/server/internal/domain/battle.go:685-692` | 胜利时 `EnergyOnWin = 5`，单局封顶 `MaxEnergyPerBattle = 15` |
| 关卡 EnergyCost 生成 | `laiyipao/server/internal/domain/levelgen.go:467` | `EnergyCost: 5 + ch.ID`（按章节） |
| 关卡落库 | `laiyipao/server/internal/seeder/seed.go:251-275` | `INSERT ... ON CONFLICT DO UPDATE`，`energy_cost=EXCLUDED.energy_cost` |
| 运行期权威 | `laiyipao/server/internal/service/level_authority.go:57-89` | 从 `levels` 表读，`playerAuthorityTable = "table"` |

⚠️ 一个运维含义：因为种子是 `ON CONFLICT DO UPDATE`，**后台改过的 `energy_cost` 会在下一次跑种子时被生成器值覆盖**。
这是现状，不在本轮改动范围。

## 2. 参数与公式

常数（均取自代码，不另写一份）：

- 回复间隔 `I = 6` 分钟；体力上限 `M = 120`；胜利返还 `W = 5`。
- 每日自然恢复 `D = 24h / I = 240` 点（上限只影响存量，不影响一天的总产出）。
- 单局毛耗时（分钟）`= EnergyCost × I`。
- 满体力可打 `= M / EnergyCost`。
- 毛打/天（全负）`= D / EnergyCost`。
- 胜利净耗 `= EnergyCost − W`；胜利净打/天 `= D / (EnergyCost − W)`。

## 3. 对照表（由生成器实测，`EnergyCost = 5 + 章节号`）

| 章节 | 起始关 | 结束关 | EnergyCost | 单局回复(分钟) | 满体力可打 | 毛打/天 | 胜利净耗 | 胜利净打/天 |
|---|---|---|---|---|---|---|---|---|
| 1 | 1 | 20 | 6 | 36 | 20 | 40 | 1 | 240 |
| 2 | 21 | 40 | 7 | 42 | 17 | 34 | 2 | 120 |
| 3 | 41 | 60 | 8 | 48 | 15 | 30 | 3 | 80 |
| 4 | 61 | 80 | 9 | 54 | 13 | 26 | 4 | 60 |
| 5 | 81 | 95 | 10 | 60 | 12 | 24 | 5 | 48 |
| 6 | 96 | 100 | 11 | 66 | 10 | 21 | 6 | 40 |

读法：一天自然恢复 240 点。全负打法（不返还）下，最便宜的章节能打 40 局/天，最贵的 21 局/天；
全胜打法下因为每局返还 5 点，净耗从 1 到 6，局数从 240 到 40。真实值落在这两列之间，
取决于胜率。

## 4. 复算 / 生成命令

校验（表与生成器逐格对账，且无缺行）：

```
cd laiyipao/server && go test ./internal/service -run TestEnergyPacingTableDoc -count=1 -v
```

重新生成上表（把输出粘回第 3 节）：

```
cd laiyipao/server && go test ./internal/service -run TestEnergyPacingTableDoc -count=1 -v -args -print-energy-pacing
```

带库对账（levels 表 100 行与生成器一致；无测试库时 Skip）：

```
cd laiyipao/server && go test ./internal/service -run TestEnergyPacingTableMatchesDatabase -count=1 -v
```

## 5. 边界断言（判据本体）

`energy_pacing_test.go` 的 `checkPacingRows` 断言：

1. **表与生成器逐格一致**：章节范围、EnergyCost、回复分钟、满体力局数、毛/净每日局数全部按代码常数重算并比较。
2. **无缺行 / 无重复行**：六章各一行，关卡范围并起来是 1..100；带库臂另验 `levels` 表恰 100 行。
3. **胜利不许零净耗**：`EnergyCost > EnergyOnWin`。否则通关返还抵掉全部消耗，可无限打。
4. **满体力至少能开一局**：`EnergyCost <= walletEnergyMax`。
5. **节奏下限**：最贵的一关毛打也要 ≥ `minDailyGrossPlays = 20` 局/天。
   这是**提案阈值**（240 ÷ 12 = 20），不是既有产品值；改它要同时改这里与文档。

注入反证（同一文件，`TestEnergyPacingCheckerCatchesInjection`）：把 EnergyCost 改成 999、
删掉一行、把胜利净耗改成 0，判据分别报出（原文见测试输出），证明上面五条不是恒真。

## 6. 不平衡观察（如实报告，不改数值）

- EnergyCost 从 6 到 11（+83%），而胜利返还固定 5 ⇒ **净耗从 1 到 6（6 倍）**。
  第一章通关几乎是免费的（净耗 1），第六章是第一章的 6 倍。
- 毛打/天从 40 降到 21（−47.5%）：越往后的章节，同样的等待时间能打的局数越少。
  如果这是刻意的难度/付费节奏，那没有问题；如果不是，这是数值面的产品决定，
  本文件只把它量出来。
- 单局最长要攒 66 分钟（第 6 章）：一天 240 点也只够 3.6 局满耗；满体力 120 点刚好 10 局。

## 7. 不做 / 边界

- 不改任何 EnergyCost、回复速率、上限或返还值（产品决定）。
- 不改 `LoadWallet` 的结算口径，也不改种子覆盖后台改值的现状（另属配置权威问题）。
- 表只覆盖「自然恢复 + 开战扣费 + 胜利返还 + 放弃全退」这一条主线；商店/邮件/任务发放的体力不在表内。
