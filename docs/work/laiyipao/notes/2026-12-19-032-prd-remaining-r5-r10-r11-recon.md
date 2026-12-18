# 2026-12-19 PRD 遗留 R5/R10/R11 复核收口（t434）

对 `docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md` 标记的三项「真缺陷未做」逐项复核**当前字节**，不沿用旧 recon 结论。任务边界：不碰 `.local.keys`，不 git add/commit/push，大改先给选项不硬做。

## 判定总表

| 项 | 旧 recon 判定 | 当前字节判定 | 是否需改动 |
|---|---|---|---|
| R5 版本化（P1） | 真缺陷未做（仍 `whole-battle/v2`） | **已收口**（`whole-battle/v3`） | 否 |
| R10 100 关基线重跑（P2） | 真缺陷未做 / 无当前实测证据 | **测试已存在且全绿**，但注释数字陈旧 | 否（仅记实测，注释滞后不属本任务范围，见下） |
| R11 文档同步（P2） | 真缺陷未做（仍推荐 b / D1 已实施 b） | **已收口**（追加说明已对齐 a） | 否 |

三项均无需产品代码改动。本轮为纯复核 + 实测取证；「宁缺毋滥」，不凑数改代码。

## R5 版本化 —— 已收口（v3）

`laiyipao/server/internal/service/recompute_engine.go`：

- `:54` `const RecomputeEngineVersionWholeBattle = "whole-battle/v3"`（旧 recon 时的 `v2` 已升）。
- `:47-49` 注释记录 v1→v2（t41 反应溅射）；`:50-53` 新增记录 v2→v3（R660：关卡来源改为 `levels` 表权威，运营改表后 `replay_hash` 与 v2 不同，旧 v2 台账保留、不对旧 hash 放宽 enforce/I-6、新对局记 v3）。
- `:160` `EngineVersion` 字段引用该常量。

判定：**已做**。版本语义是「公式/行为标识」——关卡权威来源从生成器变为 `levels` 表是行为/口径变更，升 v3 正确。旧 recon「仍 v2」结论过时。不加新版本、不加测试（现有常量守卫已够）。

## R10 100 关基线 —— 测试全绿，实测数字需更新认知

### 实测（本机，2026-12-19）

命令：`npx vitest run src/game/difficulty.test.ts src/game/no_deadlock.test.ts --config vitest.config.ts`（workdir `laiyipao/miniapp`）

```
 Test Files  2 passed (2)
      Tests  15 passed (15)   # no_deadlock 6 + difficulty 9
   Duration  1.28s
```

星分布（脚本解析 `[diff]` 行，连跑两次结果完全一致，排除随机漂移）：

```
RUN1 TOTAL=100 STAR3=96 STAR2=3 STAR1=1 STAR0=0
RUN2 TOTAL=100 STAR3=96 STAR2=3 STAR1=1
```

即当前默认构筑 **3 星 96 关 / 2 星 3 关 / 1 星 1 关**。非 3 星的三关：关 68（star=2）、关 82（star=1，杀 57/65 漏 8 hp36.1%）、关 99（star=2，hp31.3%）。关 96 为 lost（唯一未通关），但按 `difficulty` 口径记 star=2。

`no_deadlock` 汇总：`won 99 / lost 1，平均 177s，最长 413.8s`；`INTENTIONAL_WALLS = new Set([96])`（`no_deadlock.test.ts:228`）仍成立——关 96 是预置的「单点墙」，其 lost 是设计内、非死锁。

### 与旧基线对比：分布变化，非漂移

- 旧数字（`difficulty.test.ts:178` 注释）：3 星 89 / 2 星 7 / 1 星 4。
- 当前实测：3 星 96 / 2 星 3 / 1 星 1。
- 差异方向：3 星关 +7，低星关减少。原因可从当前字节解释——`burn_cloud` 持续火区已于 2026-12-15 实施（`engine.ts:262-264, 599, 1883-1886, 2033-2093`；`elements.ts:116` 注释「持续火区已实现」；`burn_cloud.test.ts:20`），默认构筑在带火区的关卡拿到更多伤害分，更多关越过 3 星门槛（`star_targets` 末档 = `max_score × 980‰`）。这是**确定性的分布变化**（游戏行为变更导致），不是测试不稳定/随机漂移（两次实测逐关一致）。

判定：**测试本身已存在且全绿，100 关基线有当前实测证据**。`difficulty.test.ts:178` 的「89/7/4」注释是 2026-12-15 burn_cloud 实施前的旧快照，属陈述滞后；但本任务 R10 口径是「实跑基线 + 把实测数字写进 note」，未授权改测试注释，且改注释不影响任何断言，故本轮不改。若要更正该注释（纯文字，零风险），可作为后续 trivial 单独处理。

## R11 文档同步 —— 已收口（追加说明已对齐 a）

三处当前字节均已用「追加说明、不改写原文」策略对齐最终拍板的 (a) `levels` 表权威：

1. `docs/projects/laiyipao/04-决策记录.md:35-41` 仍保留原推荐 (b) + 改文案，但紧接 `:44-49` 有明确追加：「2026-12-15 追加（推翻上述推荐，不改写原文）：最终改走 (a) `levels` 表权威」，并给出缓存/失效与 replay_hash 契约的处理说明。
2. `docs/projects/laiyipao/04-决策记录.md:150` D1 批注区：`已实施（b）2026-10-20；2026-12-15 推翻改走 (a) 表权威`，并列出现形态变化（`player_authority: "table"` / `applied_to_players: true`）。
3. `docs/work/cross/research/2026-12-14-next-evolution/04-laiyipao-opportunities.md:113-114`：条目 9 建议动作仍写二选一，但 `:114` 紧跟「2026-12-15 已拍板并实施 (a)：D1 表权威…」。

判定：**已做**。旧 recon 说的「仍推荐 b / D1 只写已实施 b」是追加说明之前的快照；当前字节三处都有对齐说明，且与 R5 的 v3 口径（关卡来源 = levels 表权威）一致。按任务 R11「只改陈述，不改决策」——当前陈述已与现状对齐，无需再改。

## 门禁

| 命令 | 结果 |
|---|---|
| `npx vitest run src/game/difficulty.test.ts src/game/no_deadlock.test.ts --config vitest.config.ts` | EXIT=0，2 files / 15 tests passed |
| `node scripts/check-docs-integrity.mjs`（仓库根） | EXIT=0，63 份 solutions 全有 module 字段、失效 0、.tmp-* 0、规模指标 5 项 |

## 结论

三项遗留均为「已收口」或「测试已存在且全绿」，无一需要产品代码改动。唯一发现是 `difficulty.test.ts:178` 的星分布注释停留在 burn_cloud 实施前（89/7/4 → 实测 96/3/1），属陈述滞后、不影响断言，未在本任务内改（R10 口径未授权改注释）。

## 参考

- 旧 recon：`docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md`
- R5 版本策略：`laiyipao/server/internal/service/recompute_engine.go:47-54`
- R10 基线测试：`laiyipao/miniapp/src/game/difficulty.test.ts`、`laiyipao/miniapp/src/game/no_deadlock.test.ts`
- R11 决策记录：`docs/projects/laiyipao/04-决策记录.md:35-49,150`；机会报告 `docs/work/cross/research/2026-12-14-next-evolution/04-laiyipao-opportunities.md:113-114`
