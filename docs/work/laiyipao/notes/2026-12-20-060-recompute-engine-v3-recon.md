# 060 · R5 引擎版本 v3 核查复核（t542）

- 日期：2026-12-20
- 任务：t542（attempt 2）
- 来源：审计 `docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md` R5/I-11 判「真缺陷 P1（未做）」：`recompute_engine.go:50` 仍 `whole-battle/v2`，算法改了但版本未升。
- 结论：**该诉求已闭环，无需改动。** 审计自身 `:110` 已追加「已修 `82a9a8486`」。本单复核确认现状、验证守卫有效性，未改产品代码。

## 1. 核查：版本现状

| 项 | 现状 | 证据 |
|---|---|---|
| 版本常量 | `whole-battle/v3` | `recompute_engine.go:54` `const RecomputeEngineVersionWholeBattle = "whole-battle/v3"` |
| 迁移记录 | v1→v2→v3 均已记 | `recompute_engine.go:47-53`：v1→v2（t41 反应溅射）；v2→v3（R660 关卡改 levels 表权威） |
| 台账写入 | 用 v3 | `recompute_engine.go:160` `EngineVersion: RecomputeEngineVersionWholeBattle` |
| 守卫测试 | 存在且可证伪 | `recompute_engine_version_test.go:19` `TestRecomputeEngineVersionIsV3`，用**字面量** `"whole-battle/v3"` 做期望（非同义反复） |
| git 提交 | 已落地 | `82a9a8486`（R660 引擎 v3）、`bf91ecaa1`（t480 新增字面量守卫） |

行号已从审计时的 `:50` 漂移到 `:54`（中间插入 v2→v3 注释），审计描述的行号已过时。

## 2. 影响面 / "旧快照失效"前提核查

任务描述称「按版本键缓存的旧快照不会失效」。逐点核查全部使用点后确认——**当前代码里 `engine_version` 不是缓存键，不存在需失效的快照缓存**：

- `settle_recomputes` 表的 `engine_version` 是**台账标签**：记「哪个引擎判的不符」（`recompute_engine.go:41-67` 注释、`:160` 写入）。
- 它还用作**熔断统计的过滤维度**：`recompute_gate.go:620-632` `recomputeMismatchRate` 用 `engine_version <> 'skills-only/v1'` 只统计引擎侧样本（t136），避免 S 段作弊证据污染引擎熔断。
- 整局重算是**每次结算实时跑**：`recomputeEngine`（`:77-171`）每次都拿存档的 `build_snapshot`+`card_picks`+`seed` 经 `domain.ReplayWithExtraBaseHp` 重跑比对，没有按版本缓存快照、没有读旧快照的分支。
- 兼容策略（代码注释 `:48-53`）：旧 v1/v2 台账保留原样用于历史对账，不对旧 hash 放宽 enforce/I-6，新对局一律记 v3。

因此 R5/I-11 的真实语义（版本标识随算法变更而升、台账可区分引擎版本、旧台账不被误当新规则处理）**已全部满足**。审计 `:64` 把「版本问题」与更根本的「结算/重算走纯生成器关卡」并列，后者也由 `82a9a8486` 一并修复（审计 `:109` 确认已修）。

## 3. 验证守卫有效性（注入反证）

守卫测试已存在，本单验证它**真能证伪**版本回退，而非摆设：

1. 记录原文件 SHA256：
   - `recompute_engine.go` = `AE4760A61564078C9544A9FC188CB9DF3EA1F04986A55DA590B41F8ACCE505F7`
   - `recompute_engine_version_test.go` = `ED699C7FB372BDFB2BDDD46A9B976DF8E2571032D9C8D4D3CB5C2A5C799D8066`
2. 注入：把常量临时改回 `whole-battle/v2` → `go test -run TestRecomputeEngineVersionIsV3` **RED**：
   ```
   recompute_engine_version_test.go:22: RecomputeEngineVersionWholeBattle = "whole-battle/v2"，
   期望字面量 "whole-battle/v3"：R5/R660 后关卡走 levels 表权威，整局重算输入已变，版本不得回退到 v2
   --- FAIL: TestRecomputeEngineVersionIsV3 (0.00s)
   ```
3. 还原为 v3，重算 SHA256 两文件**与注入前完全一致**，`git diff --stat` 对两文件为空。

→ 守卫有效：版本一旦回退 v2 必红；还原后字节级一致。

## 4. 门禁

| 检查 | 结果 |
|---|---|
| `go build ./...` | exit 0 |
| `go vet ./...` | exit 0 |
| `gofmt -l ./internal/service` | 无输出（clean） |
| 定向带库测试（一次性 PG `postgres:16-alpine`，端口 5435，用完已删） | `TestRecomputeEngineVersionIsV3` + `TestSettleRecomputeMismatchIsRecordedOnce` 均 PASS（后者含台账 engine_version 落库断言），EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | 失效 0，exit 0 |

## 5. 处置与遗留

- **未改产品代码**：核心诉求已由 `82a9a8486`+`bf91ecaa1` 完成；重复造改动（如再升一次版本）会破坏现有守卫与台账语义，得不偿失。
- 本单价值：确认审计 P1 项真实状态、纠正「按版本键缓存旧快照」这一不成立的前提、验证守卫可证伪、补齐门禁证据。
- 若 captain 认为审计条目仍需更新状态，可在审计文档追加本 note 引用（本单不改审计文件，避免越界）。
- 未 git add/commit/push，未碰 .local_keys；一次性 PG 容器已清理。
