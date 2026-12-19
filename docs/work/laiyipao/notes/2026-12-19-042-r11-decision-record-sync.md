# R11：决策记录与已实施方案同步（t468）

- 日期：2026-12-19
- 来源：`docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md` R11（文档同步，真缺陷 P2）
- 范围：`docs/projects/laiyipao/04-决策记录.md`（唯一改动）
- 原则：保留历史原文，只追加带日期的「已被取代」标注。

## 1. 现行实现的确认

- `laiyipao/server/internal/service/level_authority.go:31-32`：
  `const playerAuthorityTable = "table"`、`const tableAuthorityAppliedToPlayers = true`
  ⇒ D1 的现行方案是 **(a) `levels` 表权威**（进程内缓存 + 写后失效，`dbLevelTableSource` 读 `levels`/`level_waves`）。
- `burn_cloud` 火区：`laiyipao/server/internal/domain/elements.go:172-173` 注释「`burn_cloud` 的持续火区（2026-12-15，`triggerBurnCloud`；固定位置燃烧云，按 tick 造成伤害）」，并有 `armor_shred_test.go:58-59` 真实路径测试；提交 `ce7d2d8b6 feat(laiyipao): D2 burn_cloud 双端固定燃烧云 + aoeRadius 100 + vectors 同步`。

## 2. 逐条：原句 → 新句 → 依据

| # | 原句（file:line） | 判定 | 新句 / 处置 | 依据 |
|---|---|---|---|---|
| 1 | `04-决策记录.md:35` 「**我的推荐**：**(b) + 改文案**」 | **已被下文取代，无需改** | 不改：紧随其后的 `:44-49` 已有「**2026-12-15 追加（推翻上述推荐，不改写原文）**：最终改走 **(a) `levels` 表权威**」 | `level_authority.go:31-32` |
| 2 | `04-决策记录.md:150` 批注区 D1「**已实施（b）** 2026-10-20」 | **已被同行取代，无需改** | 不改：同一单元格已写「**2026-12-15 推翻改走 (a) 表权威**」，并对比原/现回执字段 | 同上 |
| 3 | `04-决策记录.md:151` 批注区 D2「…；`burn_cloud` 火区仍待拍板」 | **过时，已改** | 「…；~~`burn_cloud` 火区仍待拍板~~ **2026-12-19 追加：`burn_cloud` 火区已实施（2026-12-15，`ce7d2d8b6`；`triggerBurnCloud`/`updateBurnClouds`，见 `elements.go:172-173`），原「仍待拍板」已被取代**」 | `elements.go:172-173`、`armor_shred_test.go:58-59`、`ce7d2d8b6` |
| 4 | `05-已知限制.md:569`「通关 99/100（只有关 96 失败）」 | **一致，无需改** | 不改 | t465 实测 `won 99 / lost 1`（关 96） |
| 5 | `03-工程约束.md:292`「全量时 **99/100 关**拿 3 星」 | **历史叙述行，按任务约定不改** | 不改 | 当前基线 3★96/2★3/1★1 见 t465 note 041 |

其它扫描：`docs/projects/laiyipao/*.md` 里没有把 89/7/4 当当前值的叙述（该数字只在 `difficulty.test.ts:178-180` 的历史注释里，且同处已写 2026-12-19 复核为 96/3/1）。

## 3. 改动

- `docs/projects/laiyipao/04-决策记录.md`：1 行（D2 备注追加取代标注）。
- 本 note。

## 4. 门禁

`node scripts/check-docs-integrity.mjs` → EXIT=0（见任务回报）。

未碰 `.local.keys`，未 git 操作。
