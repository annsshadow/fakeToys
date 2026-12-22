# laiyipao R10：100 关难度/死锁基线重跑（t642）

日期：2026-12-20
范围：`laiyipao/miniapp`（只读；未改产品代码）
任务：t642，attempt `89895d94-cc66-403b-ac78-8d0f88c45878`

## 结论

实测与主表 R10 记载的 89/7/4 不同：现行口径是 **3 星 96 / 2 星 3 / 1 星 1**，唯一 lost 是关 96
（`INTENTIONAL_WALLS`）。判定为**文档过期**，不是关卡生成器回归：
`go run ./cmd/vectors -check` 三份导出全部 OK，`reaction_contract.test.ts` 73 条全绿；
`docs/projects/laiyipao/05-已知限制.md:96` 已记 96/3/1，并说明 89/7/4 是 burn_cloud
火区（2026-12-15）实施前的旧口径。两套基线测试也已把 96/3/1 钉死，后续漂移会显式变红。

## 实测输出（2026-12-20）

命令：

```
cd laiyipao/miniapp
npx vitest run src/game/difficulty.test.ts src/game/no_deadlock.test.ts
```

结果：`Test Files 2 passed (2)`、`Tests 16 passed (16)`。

- 星分布：`{ s1: 1, s2: 3, s3: 96 }`（`no_deadlock.test.ts` 断言；逐关日志一致）。
- 2 星：关 68、96、99；1 星：关 82；其余 96 关 3 星。
- 胜负：won 99 / lost 1。
- 唯一 lost：关 96（局内 412.9s，杀 64/65，漏 97，命中 76%，star=2）。
- `INTENTIONAL_WALLS = Set([96])`；关 95 won、关 96 lost、关 97 won → 单点墙成立
  （若关 97 也 lost，守卫的「连续墙」断言会红）。
- 汇总：平均 177s，最长 413.8s（关 100）。
- 夹具：`@vectors/smoke_levels.json`，由 `laiyipao/server/cmd/vectors` 从 Go 侧真相源导出。

## 与文档记载对比

| 来源 | 3 星 | 2 星 | 1 星 | 不可解 |
|---|---|---|---|---|
| 主表 R10（2026-12-15 快照） | 89 | 7 | 4 | 关 96 墙 |
| `05-已知限制.md:96`（现行） | 96 | 3 | 1 | 关 96（单点墙） |
| 本次实测（t642） | 96 | 3 | 1 | 关 96 |

## 为什么不是生成器回归

- `cd laiyipao/server && go run ./cmd/vectors -check` →
  `OK testdata\reaction_specs.json（7 条反应）`、
  `OK testdata\smoke_levels.json`、`OK testdata\level_seeds.json（100 关种子表）`。
  Go 侧真相源与已提交的契约/夹具完全一致，关卡、敌人、技能、种子没有漂移。
- `npx vitest run src/game/reaction_contract.test.ts` → 73 passed：
  TS 侧反应表与 `server/testdata/reaction_specs.json`（唯一仲裁者）一致。
- 分布变化来自引擎/计分口径的产品性变更（火区伤害分整体上移；漏怪代价改为随底血
  等比缩放后关 96 成为难度墙），已由 `05-已知限制.md:96` 记录；测试注释亦说明
  2026-12-19 连跑两次逐关一致，不是随机漂移。

## 未做

- 未改任何产品/测试代码（只读为主，无回归需要修复）。
- 未使用 git（任务要求不 git），未碰 `.local.keys`。
