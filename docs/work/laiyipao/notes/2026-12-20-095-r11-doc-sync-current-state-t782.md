# 2026-12-20 R11 文档同步（当前态口径）—— t782

> 性质：文档修正（只改文档，不碰代码/.local.keys，不 git 操作）。任务 t782，attempt 2。

## 结论

R11「文档同步」在**决策记录本体**上确已闭环（`04-决策记录.md:44-49` 与 `05-已知限制.md:264-274` 都有 2026-12-15「推翻 (b) 改走 (a) 表权威」追加说明，符合"追加不覆盖"惯例，note 032/042/091 已判同步）。但**审计主表 R11 只列了决策记录与机会报告两处**，遗漏了 `docs/projects/laiyipao/` 下 6 个把**旧口径当当前态**写、`且无任何推翻说明`的项目文档——这些是真正会误导读者/对接方的缺口。本轮一次性补全并更正。

判据：真实代码回执是 `player_authority="table"` / `applied_to_players=true`（`laiyipao/server/internal/service/level_authority.go:32` `tableAuthorityAppliedToPlayers = true`，`adminapi.go:202-203,297-298` 写回执，`level_authority_test.go:56-68` 断言），玩家侧 `/levels/:id`、`/config`、开战、结算、回放、诊断均读 `levels`/`level_waves`（`level_authority.go:349-382`）。凡描述"系统现在如何工作"的当前态段落写 `generator`/`false`/`不生效` 即为误导；明确标注日期的历史快照段落保留。

## 改了什么（7 个当前态段落，5 个文件）

| 文件 | 原（误导） | 现（对齐表权威） |
|---|---|---|
| `docs/projects/laiyipao/04-决策记录.md:35` | `**我的推荐**：**(b)+改文案**` 无就地标注 | 就地加「2026-12-15 已被下方追加推翻，最终走 (a) 表权威，见 :44-49」导航标注；原推荐文字与时间线不删不改 |
| `docs/projects/laiyipao/07-系统架构.md:427-433` | 时序图「玩家侧权威=生成器 / 玩家路径读 GenerateLevel→本次编辑不生效 / regenerate 同样不影响玩家路径」 | 改「权威=表，D1 已改走 (a) / 玩家路径读 levels→编辑生效 / 写后失效→玩家侧生效」 |
| `docs/projects/laiyipao/07-系统架构.md:442-445` | 整段疑问解释「为什么后台改关卡对玩家没影响 / D1 拍板权威=生成器 / levels 不是玩家路径输入」 | 重写为「写 levels 与玩家路径同源 / D1 改走 (a) 表权威 / levels 是玩家侧输入（缓存+写后失效+30s TTL，故障降级）」 |
| `docs/projects/laiyipao/08-服务端.md:480-481` | 「generator 路线下 applied_to_players 恒为 false，编辑不影响线上」 | 「当前走 (a) 表权威，applied_to_players 为 true，编辑即时生效」 |
| `docs/projects/laiyipao/10-运营后台.md:121` | 字段表 `player_authority=generator=本页编辑只是规划记录` | `table=玩家侧读 levels 表，本页编辑即时生效` |
| `docs/projects/laiyipao/10-运营后台.md:159-164` | D1 语义引用块整段「权威是生成器 / 编辑不影响线上 / generator+false」 | 重写为「权威是 levels 表 / 编辑即时生效 / table+true / 降级说明 / 留痕指向 04-决策记录.md:44-49」 |
| `docs/projects/laiyipao/11-API参考.md:788,796,816` | JSON 示例 `generator+false`、说明「编辑不影响线上」、regenerate「不影响玩家路径」 | `table+true`、说明「即时影响线上玩家」、regenerate「写后失效→玩家侧读新值」 |
| `docs/projects/laiyipao/12-数据模型.md:103-104` | 「运营与分析读面，不是玩家路径输入源（D1 权威=生成器）」 | 「既服务运营读面也是玩家路径输入源（D1 改走 (a) 表权威）」 |

## 全仓过时表述清单（任务步骤 3，一次性列全）

搜索式覆盖 `player_authority=generator` / `applied_to_players=false` / `玩家侧权威=生成器` / `编辑不影响线上` / `本页编辑规划记录`，范围含 `docs/`、`laiyipao/`（含 docs/work 之外）：

**已更正（当前态误导，8 段 / 6 文件）**：见上表。

**保留（历史快照，带日期或复核追加，按"不改历史段落时间线"纪律不动）**：
- `docs/projects/laiyipao/04-决策记录.md:150` — D1 批注区原/现回执对比，已写明「推翻改走 (a)」。
- `docs/projects/laiyipao/05-已知限制.md:245-274` — 第 23 条「第 107 轮发现」+ `:264` 2026-12-15 追加推翻，明确标注历史状态。
- `docs/work/cross/research/2026-12-14-next-evolution/04-laiyipao-opportunities.md:111,113` — `:113` 有 2026-12-20 复核追加，原文保留为历史快照。
- `docs/work/laiyipao/notes/2026-11-08-003-...:62` — 2026-11-08 决策当时的 (b) 方案记录。
- `docs/work/laiyipao/plans/2026-12-15-001-...-prd.md:55,113` — PRD 任务描述本身（R4 要把旧断言改成新断言），是"要改什么"的规格，非现状陈述。
- `docs/work/laiyipao/notes/2026-12-20-091-...:28` — 复核 note 对 opportunities.md 问题的引用说明。
- 同题其它无关命中：`10-later-completion-recon.md:147,416` 是 oa4rust 拆分决策的「推荐(b)」，与 R11 无关；`07-系统架构.md:200`、`05-已知限制.md:73,82`、`03-工程约束.md:197` 的「不生效」讲的是令牌过期/速率裁剪/功能缺陷，与关卡权威无关。

## 门禁

- `node scripts/check-docs-integrity.mjs`：失效 0，EXIT=0（见下）。
- 无代码改动，未跑 build/vet/test（本任务只改文档）。
- git：未 add / commit / push；未碰 `.local.keys`。

## 治理建议（给 captain）

审计主表 R11 行（`audits/2026-12-15-001-prd-remaining-recon.md:38`）只列了决策记录与机会报告两处缺口，导致后续单反复判"已闭环"却漏掉 6 个当前态项目文档。建议派单时把 R11 范围明确为「`docs/projects/laiyipao/` 全量当前态段落 + docs/work 复核」，避免第 2 次遗漏。
