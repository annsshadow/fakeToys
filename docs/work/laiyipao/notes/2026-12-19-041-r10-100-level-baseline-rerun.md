# R10：100 关基线重跑并留证（t465）

- 日期：2026-12-19
- 来源：`docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md` 重点发现 D（R10 真缺陷 P2：未做/无证据）
- 结论：**文档基线过时，不是回归**。零代码改动。

## 1. 命令与输出原文

```
cd laiyipao/miniapp
npx vitest run src/game/difficulty.test.ts src/game/no_deadlock.test.ts
```

结果：

```
 ✓ src/game/no_deadlock.test.ts (6 tests) 4ms
 ✓ src/game/difficulty.test.ts (9 tests) 110ms
 Test Files  2 passed (2)
      Tests  15 passed (15)
    Duration  1.50s
EXIT=0
```

## 2. 当前 100 关基线（从测试打印的逐关行统计）

- 难度分布（默认构筑，`[hang]` 行 `star=N` 逐关计数）：
  **3★ 96 关 / 2★ 3 关 / 1★ 1 关 / 0★ 0 关**（共 100）。
- 结局：`[hang] 汇总：won 99 / lost 1，平均 177s，最长 413.8s`。
- 唯一失败：`[hang] 关 96 lost 412.9s | 杀 64/65 漏 97 命中 76% star=2` ——
  正是 `no_deadlock.test.ts:228 INTENTIONAL_WALLS = Set([96])` 的刻意难度墙；
  其「单点墙」判据（下一关必须又能过）也通过。
- 死锁：无（`phase === 'wave'` 的关卡 0 条；无关卡触发停滞兜底）。

## 3. 与文档基线不一致处与判定

| 文档位置 | 旧数 | 当前实测 | 判定 |
|---|---|---|---|
| `difficulty.test.ts:178-180`（旧注释） | 3 星 89 / 2 星 7 / 1 星 4 | 96 / 3 / 1 | **过时**（同文件 :178-180 已写明 2026-12-19 复核为 96/3/1，旧数写于 burn_cloud 之前） |
| `docs/projects/laiyipao/05-已知限制.md:569` | 通关 99/100（只有关 96 失败） | won 99 / lost 1（关 96） | **一致**，无需改 |
| `docs/projects/laiyipao/03-工程约束.md:292` | 「全量时 99/100 关拿 3 星」 | 96/100 | 历史叙述行（3 星门槛 750‰ 时代）；不改写历史表，以本条 note 与本文件 §2 为当前权威 |

判定依据（不是回归）：
1. 当前重跑直接得到 96/3/1，且 `difficulty.test.ts` 的全部断言（难度递增、星级门槛可达、最难关 3 星非白送、前 25 关满养成可 3 星）与 `no_deadlock.test.ts` 全部断言（无死锁、无停滞兜底、命中率、单点墙）均通过。
2. `git log` 显示分数口径在其后确有变更：`ce7d2d8b6 feat(laiyipao): D2 burn_cloud 双端固定燃烧云 + aoeRadius 100 + vectors 同步`、`be4f7fa75 test(domain): 钉住 StarTargetRatio/ScoreFullAtSec`、`ffef9a788 refactor(laiyipao): 分数规则改为服务端下发`。
3. 无任何「通关数」变化（99/100 与文档一致）。

## 4. 改动

- 零代码改动；未改文档（上面 §3 已说明哪些是历史行）。
- 本 note 是唯一新增文件。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `npx vitest run src/game/difficulty.test.ts src/game/no_deadlock.test.ts` | EXIT=0（15 passed） |
| `npm run type-check` | 未跑：本轮无 TS 改动（任务口径「涉及 TS 时」） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0 |

未碰 `.local.keys`，未 git 操作。
