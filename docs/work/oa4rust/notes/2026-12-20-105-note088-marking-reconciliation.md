# note 088「已处理」标注 × git 落地 对账（T701，只读）

- 日期：2026-12-20
- 性质：只读对账。除本 note 外未改任何文件；未改 note 088 的其它行；未做 git 写操作。
- 对照面：`docs/work/oa4rust/notes/2026-12-20-088-source-assertion-inventory.md` 里的 14 处「已处理」标注 + 文末「已知已处理族」名单
  × `git log --oneline -40` × 当前工作树（`git status --porcelain -- oa4rust/frontend`）。

## 1. 差异表

| 族 | note 088 标注 | 证据（commit / 工作树） | 结论 |
|---|---|---|---|
| `JPushApp.test.ts` | 已处理（t690） | `2b33828fb`（JPush 行为守卫），标注明说「文本断言待删」 | 一致（部分，已如实写） |
| `R495.teamAttendanceExceptions` | 已处理（t691，note 103） | `0b69bf039`；note `103-r495-source-to-behavior.md` 在盘上 | 一致 |
| `AppShell.aiShell`（表行 :154） | 已处理（t692，note 104） | `71ab641bc`（行为用例）；`193e99847`（t694 主题修复）；工作树 `M AppShell.aiShell.contract.test.ts` 未提交 | 部分偏差：标注成立，但有未提交改动 |
| `AppShell.aiShell`（Top10 :175） | **同一格同时写**「已处理（t700）」与「已处理（t692）」 | 同上；t700 仍在跑 | **偏差：双重/自相矛盾标注** |
| `ApprovalTaskDetail.assign`（表行 :42 与 Top10 :176） | 已处理（t695，note 105） | **零提交**；工作树 `M ApprovalTaskDetail.assign.contract.test.ts`、`?? ApprovalTaskDetail.assign.behavior.test.ts`；t695 仍 in_progress；note `105-approvaltaskdetail-assign-behavior.md` 已存在 | **偏差：标注先于提交/收口** |
| `R488.contentWrites` | 已处理（t696，note 095） | `a13eb70b9`；note `095-r488-content-writes-behavior.md` | 一致 |
| `R14.workbenchTodo` | 已处理/复查 | `a6538dbd7`、`354bf7def`（t684） | 一致（复查已做） |
| `R21.contentDetail` | 已处理/复查 | `020e48a90`（R21 行为断言，note 092） | 一致 |
| `R29.approvalCc` | 已处理/复查 | `247d76ba7`、`3e1e6e143`、`270d4d722` | 一致 |
| `R35.workbenchStarted` | 已处理/复查 | `b52ffce2f`、`63a4f641d` | 一致 |
| `R487.startProcess` | 已处理/复查 | `1723e578a`、`2578085e1`、`02673a421`、`c8d93a81a` | 一致 |
| `R515.collectPage` | 已处理/复查 | `63a4f641d` | 一致 |
| `R55.logViewer` | 已处理/复查 | `d531ebc42`（notes 086/089） | 一致 |
| `R91.workbenchPendingContent` | 已处理/复查 | `d531ebc42` | 一致 |
| 已知族名单：`R119` | 列表标注 | `f79fd216f` | 一致 |
| 已知族名单：`R41` | 列表标注 | `9dc1ebe93` | 一致 |
| `R80.contentReviewList`（表行 :140） | **无标注** | `3471ef9e2`（t668 已转行为） | **偏差：落地未标注** |
| `R143.personDetailEmail` | **无标注** | `9c6ad60d4`（t666 已转行为） | **偏差：落地未标注** |
| `R516.draftBox`（表行 :97） | **无标注** | `36d0ac0c5`（t693 已把 ④ 转行为）；工作树另有 `M R516…`、`M DraftBoxView.vue`、`?? DraftBoxView.continueEdit.test.ts` 在途 | **偏差：部分落地未标注**（另有在途，勿动） |
| `R300`（AppShell 契约） | 当前 note 088 **无此族标注** | 历史上曾标错，后续已消；现由 t700 处理 | 无需对账（标注已不存在） |

## 2. 偏差汇总（只记录，不擅改 note 088）

1. **t695 ApprovalTaskDetail.assign**：标「已处理」但无提交，且任务仍在跑。建议等措施落定并提交后再保留标注。
2. **AppShell.aiShell**：表行与 Top10 两处口径不一致，Top10 同一格同时写了 t700 与 t692；工作树还有未提交的 contract 文件。
3. **R80 / R143**：已经转换并有提交，但清单里没有「已处理」标注。
4. **R516**：已有提交级转换，但清单无标注；当前又有在途改动，需等其收口再判。
5. **R300**：清单里已无标注，历史误标已消。

## 3. 门禁

`node scripts/check-docs-integrity.mjs` → 见任务回执（本 note 落在既有文档树）。

## 4. 边界

- 只读：除本 note 外零文件改动；没有对任何族做转换，也没有修产品代码。
- 未碰 `.local.keys`，未 git add/commit/push。
- 方法限制：本仓有 amend 改写提交的先例，哈希会变；对账以**当前 HEAD 的内容**与当前 `git log` 为准，
  不把旧哈希当永恒事实。
