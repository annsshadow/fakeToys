# 094 · R10 100 关难度/死锁基线重跑复核（t779，重复派单，第 3 次确认闭环）

- 日期：2026-12-20
- 任务：t779（attempt 2，attempt 1 stale 重派）
- 范围：`laiyipao/miniapp/`（只读取证 + 独立重跑，无产品/测试代码改动）、本 note
- 来源：PRD 侦察 `docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md` 主表 R10（`:37`）判「真缺陷 P2（未做/无证据）」。

## 1. 结论先行

**R10 已闭环，无需改代码；本单是重复派单（第 3 次同题）。** 任务背景（89/7/4、`:228 INTENTIONAL_WALLS`）是 2026-12-15 历史快照：审计再复核段已两轮闭环——t642（`:139`，note 083）重跑并钉死 96/3/1，t647（`:151`，note 085）独立重跑 + 全门禁 + 判级「已做」。本轮按任务要求独立重跑基线，实测与历史逐关一致、无漂移，不改任何产品/测试代码。

## 2. 重复派单来源

同一过时审计条目（R10「89/7/4 未重跑」）已被派单 3 次：

| note | 任务 | 结论 |
|---|---|---|
| `2026-12-20-083-r10-100-level-baseline-rerun.md` | t642 | 首次重跑，钉死 96/3/1、lost=[96] |
| `2026-12-20-085-r10-baseline-rerun-t647.md` | t647 | 独立重跑 + 全门禁，判级「已做」 |
| **本 note 094** | **t779** | **第 3 次确认闭环，重复派单来源 = 12-15 审计主表 R10/复核表仍停留旧快照** |

根因：审计主表 R10（`:37`）与复核表（`:112`）虽在文末（`:139`/`:151`）追加「已重跑/已做」段，但主表数字仍写 89/7/4、任务模板直接引用主表，导致同一诉求反复进入队列。**建议**：把主表 R10 与 `:112` 的判级/数字同步为「已做 / 96-3-1」，防第 4 次重复派单。

## 3. 权威口径判定

- **测试钉住的是行为，是权威**：`difficulty.test.ts:178-180` 注释记 3 星 96 / 2 星 3 / 1 星 1，`no_deadlock.test.ts:274-288` 有 R10 基线守卫断言 `{s1:1,s2:3,s3:96}`、`lost=[96]`、`won=99`（漂移显式变红，不许静默掩盖）。
- **文档是说明，已对齐**：`docs/projects/laiyipao/05-已知限制.md:96` 已记 96/3/1，并说明 89/7/4 是 burn_cloud 火区（2026-12-15）实施前的旧口径——伤害分整体上移使分布确定性变为 96/3/1，非随机漂移。
- 结论：文档与代码一致，无需改文档或修代码。89/7/4 是历史快照，不是当前基线。

## 4. 独立重跑实测（本轮）

命令：`cd laiyipao/miniapp && npx vitest run --config vitest.config.ts src/game/difficulty.test.ts src/game/no_deadlock.test.ts`

```
Test Files  2 passed (2)
Tests       16 passed (16)
```

逐关日志（`[hang] 关 N … star=M`）与 t642/t647 逐关一致，关键关位：

| 关 | phase | star | 备注 |
|---|---|---|---|
| 68 | won | 2 | 2 星关 |
| 82 | won | 1 | 唯一 1 星关（漏 8） |
| 95 | won | 3 | 墙前关 |
| 96 | **lost** | 2 | 唯一 lost，`INTENTIONAL_WALLS=Set([96])` 单点墙（漏 97） |
| 97 | won | 3 | 墙后关（证明 96 是单点墙） |
| 99 | won | 2 | 2 星关 |
| 100 | won | 3 | — |

汇总：`won 99 / lost 1`。星分布以测试断言为准（覆盖全部 100 关）：**3 星 96 / 2 星 3 / 1 星 1**（2 星关 68/96/99，1 星关 82），与 `no_deadlock.test.ts:284-287` 守卫完全吻合。

**难度失衡检查**：无 0 星关、无多解异常；唯一 lost=96 是刻意设计的单点墙（95/97 均 won），属预期难度拐点，非失衡。按纪律不擅自调参（如需调整须产品拍板）。

## 5. 门禁

| 检查 | 结果 |
|---|---|
| `go build ./...` | exit 0 |
| `go vet ./...` | exit 0 |
| `gofmt -l internal` | 无输出（clean） |
| `vue-tsc --noEmit -p tsconfig.json` | exit 0 |
| `tsc --noEmit -p tsconfig.vitest.json` | exit 0 |
| 基线 `vitest run difficulty.test.ts no_deadlock.test.ts` | 2 files / 16 tests passed，exit 0 |
| `node scripts/check-docs-integrity.mjs` | 58 份 solutions、失效 0、临时产物 0，exit 0 |

（本单无产品代码改动，Go 门禁仅确认工作区无漂移；全量 `npm test` 已由 t647 note 085 跑过 2725 passed，本轮只跑 R10 定向基线 + type-check。）

## 6. 清理与纪律

- 未 git add/commit/push，未碰 `.local_keys`，未起容器，未动其它子项目。
- 工作树 `laiyipao/` 零改动；仅本 note 未跟踪。

## 7. 遗留 / 后续单

- R10 已闭环：96/3/1、lost=[96]、won=99 已钉死在测试守卫，文档已对齐。
- **重复派单治理**：审计主表 R10/复核表 `:112` 与派单模板需同步标「已做 / 96-3-1」，防第 4 次重复派单。
- 若将来平衡参数变更导致星分布漂移，`no_deadlock.test.ts:274-288` 会显式变红，须同步更新测试断言与 `05-已知限制.md`，并重跑本基线留证。
