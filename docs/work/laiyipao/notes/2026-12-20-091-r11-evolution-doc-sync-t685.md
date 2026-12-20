# 091 — R11 决策记录与演进研究文档同步到现状（t685）

- 日期：2026-12-20
- 任务：t685（attempt 2；attempt 1 被重派 stale）
- 范围：`docs/work/cross/research/2026-12-14-next-evolution/04-laiyipao-opportunities.md`（唯一改动）、本 note。仅文档，未改产品/测试代码。
- 来源：审计 `docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md:38`（R11 真缺陷 P2）、`:76-77`、`:111`。

## 结论先行

任务背景点名的两处「过时」**早已同步**（R11 是第 5 次处理，note 032→042→069→084 反复确认无需再改）；但演进研究文档里**三处从未被任何 note 点名的 D1 过时事实描述**是真实遗漏 —— 本次按既定惯例（保留历史原文 + 追加带日期取代说明）补上。与 note 084（t645）同族：宁可如实交表，不按过期快照制造改动；发现真遗漏也如实补。

## 一、任务点名两处：已同步，无需改（证据）

| 任务背景说法 | 现行字节 | 判定 |
|---|---|---|
| `04-决策记录.md:35-41` 仍推荐 (b) | `:35-41` 保留 (b) 原文，但紧随 `:44-49` 有「2026-12-15 追加（推翻上述推荐，不改写原文）：最终改走 (a) levels 表权威」完整段，含缓存/失效、replay_hash 契约处理 | 已同步，符合任务「保留历史 + 标注取代」 |
| `04-决策记录.md:143` 仍写「D1 已实施 (b)」 | 行号有误：`:143` 实为 D5「不做的后果」；D1 在 `:150`，已写「已实施 (b) 2026-10-20；2026-12-15 推翻改走 (a) 表权威」，并列出现形态变化 | 已同步（note 084 已证伪该行号） |
| 04 机会报告 `:113` 仍「推荐 (a)」未标已拍板 | `:113` 建议动作二选一，但 `:114-115` 紧跟「2026-12-15 已拍板并实施 (a)：D1 表权威…」 | 已同步（note 032/042/069 已确认） |

代码现行口径（`laiyipao/server/internal/service/level_authority.go`）：`:18` 注释「D1（2026-12-15 产品拍板 (a) 表权威）」、`:31-32` `playerAuthorityTable="table"` / `tableAuthorityAppliedToPlayers=true`、`dbLevelTableSource` 读 `levels` 表（`:57-89`）、波次读 `level_waves`（`:91-108`）、`PlayerLevel/PlayerLevelPlayable` 读库失败降级生成器但绝不 500（`:349-382`）、写后失效 + 30s TTL（`:141`/`:384-389`）。测试 `level_authority_test.go:16 TestLevelTableIsPlayerSource` 断言表是玩家源，`:56 TestAdminUpdateLevelDeclaresAppliedToPlayers` 断言回执声明 `applied_to_players=true` / `player_authority="table"`。

## 二、真实遗漏：04 机会报告三处 D1 过时事实描述（本次唯一改动）

note 042（t468）只处理了 `04-决策记录.md`；note 032/069 对 04 机会报告只确认了 `:114` 的「已拍板」标注。以下三处引用了具体测试行号、却描述与现行测试**相反语义**，从未被任何 note 点名，会误导后来读者：

| 位置 | 过时描述 | 现行证据 |
|---|---|---|
| `04-laiyipao-opportunities.md:111` | 引 `level_authority_test.go:12-24`「现状刻画：运营调参对玩家完全不生效」、`:128-138`「产品决策走 (b)：生成器继续权威，回执声明 `applied_to_players:false`」 | 现行 `:12-24` 是 `TestLevelTableIsPlayerSource`（断言玩家读 `levels` 表）；`:55-68` 是 `TestAdminUpdateLevelDeclaresAppliedToPlayers`（断言 `applied_to_players=true` / `player_authority="table"`）。行号引用已失效、语义相反 |
| `04-laiyipao-opportunities.md:112` | 「玩家读的是代码里的生成器。运营动作是死操作，只是被明确标注了」 | 玩家侧开战/结算/回放/诊断均读 `levels`/`level_waves`，运营调参真实生效 |
| `04-laiyipao-opportunities.md:294`（原 :293） | 「玩家走纯生成器，后台改表不生效。直接改成表权威会推翻 replay 前缀…不能当顺手改动」 | 该方向已于 2026-12-15 按本条建议的「产品决策 + 版本化」路径实施，非顺手改动；replay_hash 只封 S 段不因关卡表变化失配 |

处理遵循 note 042/084 既定惯例「**保留历史原文，只追加带日期的取代说明**」：在 `:113`（证据/现状段后）与 `:295`（“别做”方向第 2 条后）各插入一条 `> 2026-12-20 复核追加（R11/t685）` 引用块，声明上述为 2026-12-14 历史快照、已被 2026-12-15 的 (a) 决策取代，并给出依据链接（`level_authority.go:18-32,57-89,349-382`、`04-决策记录.md:44-49,150`）。**未改写、未删除任何原文**，未触及代码中任何行号。

## 三、未扩大范围（故意不改）

- 04 机会报告 `:45-46`（burn_cloud 火区「仍不存在」）属 D2，note 042 已处理决策记录侧；不在 R11/D1 范围。
- 04 机会报告 `:57`「3 星分布（现 89/7/4）」属 R10，t680/note 090 已判为 burn_cloud 实施前历史快照、不改。
- 审计原文 `2026-12-15-001-prd-remaining-recon.md:38/76-77` 的「真缺陷 P2（未做）」是 12-15 历史快照，`:111` 复核表已记「已同步 `1e5f821f5`」；按 note 069 惯例不改审计原文（保留留痕）。
- `04-决策记录.md` 本轮零改动（note 042 已处理）；`05-已知限制.md` 本轮零改动（note 084 已处理）。

## 四、门禁

| 命令 | 结果 |
|---|---|
| `node scripts/check-docs-integrity.mjs` | EXIT=0（失效 0） |

本轮仅改一份演进研究文档 + 本 note，未触碰产品/测试代码与 `.local.keys`，未执行 git add / commit / push。
