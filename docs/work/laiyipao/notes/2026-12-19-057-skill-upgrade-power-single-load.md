# 2026-12-19 技能升级战力：升级前快照覆盖 level，省一次六表查询

> 任务：t538 性能 round3 剩余项复核 + 最小修复（性能专项，仅 laiyipao/server/）。
> 结论：#3、#4 已由他人/既有实现落地，无需重复；#5 本轮最小修复。

## 背景：round3 三项逐条复核

| 项 | 原描述 | 本轮取证结论 | 处理 |
|---|---|---|---|
| #3 | 管理端用户搜索缺索引，需 EXPLAIN 守卫 | commit `02f11c8c8` 已落地：迁移 `laiyipao/server/migrations/00042_users_search_trigram_index.sql` + `laiyipao/server/internal/httpapi/admin_users_search_index_test.go` 的 EXPLAIN 守卫；tracked 且工作树干净 | 无需重复 |
| #4 | 钱包发放多往返 | 已优化为 CTE 单语句（`laiyipao/server/internal/service/service.go:1079-1087` `grantWallet`，`WITH upd AS (UPDATE … RETURNING) INSERT … SELECT`，每币种 1 往返） | 无需重复 |
| #5 | 技能升级一次请求查两次构筑 | 属实：`routes.go` 原 `upgradeSkill` 在 `:711`、`:720` 各调一次 `LoadMeProfile`，每次一趟六表查询（技能/装备/专精/进度/宝石/…） | 本轮修复 |

## 口径与依据（为什么可以只查一次）

- 升级事务 `UpgradeSkill`（`laiyipao/server/internal/domain/loadout.go:187-229`）：`FOR UPDATE` 锁技能行 → `grantWallet` 扣 coin → `UPDATE … RETURNING level`。它**只改一个技能的 level 与钱包余额**。
- 战力函数 `computePower`（`laiyipao/server/internal/service/game.go`）是纯函数，只读 `build["skills"][*].level`（int）、`build["mastery_nodes"]` 长度；**不读装备/进度/宝石**。
- 因此「升级前快照 + 覆盖目标技能 level → 算战力」与「升级后重新 `LoadMeProfile` + `ComputePowerFor`」得到完全相同的战力，且 before/after 天然同源 —— 额外消除了两次独立查询之间被并发升级插入改变读数的窗口（一致性语义反而更强）。
- 失败的第二次查询保留的是 `LoadWallet`（`routes.go:729`，升级成功后回读余额失败 → 500），不是第二次 `LoadMeProfile`；`TestE2EUpgradeSkillWalletLoadFails` 依赖这一分支，未受影响。

## 改动

1. `laiyipao/server/internal/service/game.go`：新增导出纯函数
   `func ComputePowerAfterSkillUpgrade(build map[string]any, skillID int64, newLevel int) int64`
   —— 克隆 `skills` 子 map 与目标条目（不存在则新建）后覆盖 `level`，再调 `computePower`；**不改入参** `build`（调用方仍用它算 `power_before` 与其它字段）。
2. `laiyipao/server/internal/httpapi/routes.go`：`upgradeSkill` 删掉第二次 `LoadMeProfile`，改为
   `afterPower := service.ComputePowerAfterSkillUpgrade(beforeBuild, int64(id), level)`。
3. `laiyipao/server/internal/service/upgrade_power_snapshot_test.go`（新增）：4 个纯逻辑测试
   —— 战力增量 == 120、与「重查口径」等价、入参不污染、其它技能/专精保留、nil/缺技能、domain 公式常量钉住。
4. `laiyipao/server/internal/httpapi/upgrade_skill_build_load_guard_test.go`（新增）：`TestUpgradeSkillLoadsBuildOnce`，用 `go/ast` 解析 `routes.go`，数 `upgradeSkill` 函数体内 `LoadMeProfile` 调用次数必须 == 1，防止回退。
5. `laiyipao/server/internal/httpapi/routes_r13_growth_snapshot_e2e_test.go`：给 `TestE2EUpgradeSkillPowerSnapshot` 补一条关键等价性断言 —— 响应 `power_after` 必须严格等于升级后再查一次 `/api/v1/me/` 的 `power`。这是「快路径算错」的证伪点。

## SQL / EXPLAIN

- 本次 **无新增 SQL / 无新索引**：#5 是删掉一次既有的六表查询，不是改查询本身。
- #3 的索引与 EXPLAIN 守卫已在 commit `02f11c8c8` 落地（见上表），本轮只确认其存在，不重复。

## 测试输出（RED → GREEN → 注入反证）

纯逻辑与守卫：
- 改前 AST 守卫 RED：`upgradeSkill 内 LoadMeProfile 调用次数应为 1，实际 2 —— 回退到两次完整构筑加载`（EXIT=1）。
- 实现后：`TestComputePowerAfterSkillUpgrade*` 4/4 PASS、`TestUpgradeSkillLoadsBuildOnce` PASS（EXIT=0）。
- 注入反证 1：临时把 `routes.go` 改回两次 `LoadMeProfile` → 守卫 RED（实际 2）；还原后 SHA256 `A45648659DF15CA5FD23B4561E2D6B4DA33C01E5DBC7720741762968EBBE77A3` 一致，守卫恢复绿。
- 注入反证 2：临时把 `game.go:1072` 的 `clonedEntry["level"] = newLevel` 改成 `newLevel - 1`（模拟覆盖失效）→ e2e `TestE2EUpgradeSkillPowerSnapshot` RED（`升级后战力应上升：map[after:360 before:360 …]`）；还原后 SHA256 `84C71ABDAE82F9046FDF9D308123B7F2E863B89BCFF7DFE2D1CF8F87364C6550` 一致。

带库 e2e（一次性 `docker postgres:16-alpine` 容器，端口 5433；建库+migrate+seed 后跑，用完已 `docker rm -f` 删除）：
- `TestE2EUpgradeSkillWalletLoadFails` PASS（scratch 库，重命名 `user_wallets.keys` 构造 `column "keys" does not exist` → 500 分支，3.33s）。
- `TestE2EUpgradeSkillPowerSnapshot` PASS（含新增等价性断言，0.11s）。
- `TestUpgradeSkillLoadsBuildOnce` PASS。
- 组合命令 `go test ./internal/httpapi -run 'TestE2EUpgradeSkillPowerSnapshot|TestE2EUpgradeSkillWalletLoadFails|TestUpgradeSkillLoadsBuildOnce' -count=1 -p 1` → EXIT=0。

门禁：
- `go build ./...` → EXIT=0；`go vet ./...` → EXIT=0。
- `gofmt -l`（4 个改动 go 文件）→ 无输出（干净）。
- **未完全通过**：`go test ./internal/service -count=1 -p 1`（带库全包）在 602s 触发测试超时，堆栈卡在 `database/sql.(*Tx).awaitDone` 的锁等待。这是既有问题（t520 note 054 已记录全包 go test 偶发失败/慢查询 flaky），本轮改动是纯函数 + handler 一行替换，不涉及事务/并发；相关定向测试（上列）均单独通过。如实记录，不掩盖。

## 范围与提交

- 仅改 `laiyipao/server/` 与 `docs/work/laiyipao/notes/`；未 commit/push（按任务要求）。
- 工作树含他人并行改动（miniapp/oa4rust 等），本轮未触碰。
