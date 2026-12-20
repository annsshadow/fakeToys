# 084 — R11 已知限制 D1 口径同步（任务前提证伪 + 一处真实遗漏）

- 日期：2026-12-20
- 任务：t645（attempt 2）
- 范围：`docs/projects/laiyipao/05-已知限制.md`、`docs/work/laiyipao/notes/`（仅文档，未改代码）

## 结论先行

任务书要求「把 `04-决策记录.md` 里过时的 (b) 推荐改成现行口径 (c)」。核查后确认：

1. **(c) 口径在整个仓库不存在**，任务书基于过期快照且把现行口径写错；现行口径是 **(a) `levels` 表权威**。不虚构 (c)。
2. `04-决策记录.md` **已同步**，无需再改（note 042 已处理，批注区 `:150` 已写明推翻改走 (a)）。
3. 真正未被覆盖的遗漏在 `05-已知限制.md` 第 23 条 —— 本次按既定惯例补一处带日期的取代说明。

这是一次「任务前提证伪 + 定位真实遗漏」的活，与 t571 / t642 同族：宁可如实交表，不按错误前提制造改动。

## 一、(c) 口径证伪（为什么不改成 (c)）

| 证据 | 内容 |
|---|---|
| `docs/projects/laiyipao/04-决策记录.md:30` | D1 选项只有 (a) `levels` 表权威 / (b) 生成器，无 (c) |
| `docs/projects/laiyipao/04-决策记录.md:44-49` | 已追加「2026-12-15 追加（推翻上述推荐，不改写原文）：最终改走 **(a) `levels` 表权威**」 |
| `docs/projects/laiyipao/04-决策记录.md:150` | 批注已写「已实施 (b) 2026-10-20；2026-12-15 推翻改走 (a) 表权威」 |
| `docs/projects/laiyipao/05-已知限制.md:252` | 候选路径也只有 (a)/(b) |
| `docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md:38` | R11 判定原文即写「D1 已改走 (a)」 |
| 同审计 `:135` | 复核「无因本次判定而过时的推荐需更正」 |
| 全库 grep `docs/projects/laiyipao` | 无任何 (c) 口径 |

任务书称「`:143` 仍写 D1 已实施 (b)」行号亦有误：`:143` 实为 D5 的「不做的后果」，D1 条目在 `:150` 且已改为 (a)。

现行代码口径（`laiyipao/server/internal/service/level_authority.go`）：`:18` 注释「D1（2026-12-15 产品拍板 (a) 表权威）」、`:31-32` `playerAuthorityTable="table"`、`dbLevelTableSource`（`:57-89`）读 `levels` 表、波次读 `level_waves` 并用 `len(ws)` 覆盖 `WaveCount`（`:230-283`）、`PlayerLevel/PlayerLevelPlayable` 读库失败降级生成器但绝不 500（`:349-382`）、写后失效 + 30s TTL（`:141`/`:384-389`）。测试 `level_authority_test.go:16 TestLevelTableIsPlayerSource` 断言「表是玩家源」。

## 二、本次唯一改动：`05-已知限制.md` 第 23 条

该文件第 23 条（`:245-273`）仍是「决策之前」的待决口径：

- `:245`「`levels` 表不是玩家侧的关卡来源」
- `:252`「两条候选路径都要产品拍板」
- `:260-262`「在决策之前，现状由刻画测试 `level_authority_test.go` 钉住：任何把 `levels` 表接进玩家路径的改动都会让该测试变红」

而该测试现行断言的是**相反语义**（表是玩家源）。note 042（t468）的 R11 判定与审计复核（审计 `:111`）只覆盖 `04-决策记录.md` 与 04 机会报告（审计 `:113`），从未点名本条 —— 这是确实遗漏、且会误导后来读者的一处。

处理方式遵循 note 042 既定惯例「**保留历史原文，只追加带日期的取代说明**」：在 `:263` 处插入引用块，声明 D1 已于 2026-12-15 拍板走 (a) 并实施，上述待决陈述均为历史状态，现行由 `TestLevelTableIsPlayerSource` 等钉住；并给出依据链接（`level_authority.go:18-32`、`04-决策记录.md:44-49`、审计 R11 复核 `:111`、note 042）。**未改写任何原文**。

## 三、为什么没有可立项的代码缺口

任务书允许「若复核中发现确定性代码缺口则立项实施」。逐项核实后无一符合立项门槛：

- R9 override 后台交互：`docs/work/laiyipao/notes/2026-12-19-045-level-override-admin-interaction.md`（note 045 / t483）已补 seed 接口与 UI；terrain_config UI 属该批明确不改范围。
- override 细粒度字段：note 069 / t576 已补端到端断言，确认 5 个数值 override 字段全链路生效。
- 审计 `:92/:93` 的 override 后台交互与细粒度字段属 PRD Deferred（正常 0），非缺陷。
- D5（按波次轮换地形）任务书明确不做。

故本次只做文档同步，**不制造代码改动**，也不做先红后绿/注入反证（无代码缺口可证伪）。

## 四、门禁

| 命令 | 结果 |
|---|---|
| `cd laiyipao/server && go build ./...` | EXIT=0 |
| `cd laiyipao/server && go vet ./...` | EXIT=0 |
| `cd laiyipao/server && gofmt -l .` | 输出 0 行 |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（58 solutions / 67 module 路径 / 51 正文路径 / 18 互链 / 失效 0 / tracked 7336 / 规模指标 5 项） |

本次仅改文档，未触碰代码与 `.local.keys`，未执行 git add / commit / push。
