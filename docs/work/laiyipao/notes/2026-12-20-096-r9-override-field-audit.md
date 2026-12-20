# 2026-12-20 R9 关卡 override 字段真实生效审计

> 任务 t784（attempt 2）。审计源：`docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md` 主表 R9「部分已做」，复核段从未专门更新 R9。
> 范围：`laiyipao/server/internal/domain/`、`laiyipao/server/internal/service/`。仅加注释 + 可证伪测试，未改产品行为。

## 结论：无真缺陷

逐字段追踪 `levels` 表 → `level_authority` → 玩家/重算路径后，6 个字段全部有明确归宿，**没有"读了却丢弃"的字段**。分类如下。

| 字段 | 分类 | 证据（路径:行号） |
|---|---|---|
| `base_hp` | 真生效 | SELECT `level_authority.go:59` → Scan `:75` → 引擎 `baseHPMax := cfg.Level.BaseHP`（`domain/engine.go:426`）→ 结算 `validateHPLeft` 上界（`domain/battle.go:317-332`）、复活 `ReviveExtraBaseHP`（`revive.go:65`）；断言 `level_authority_test.go:109` |
| `energy_cost` | 真生效 | SELECT `:60` → Scan `:76` → 开战扣费 `game.go:133-135`、放弃退款 `battleabandon.go:90-92` |
| `star_targets` | 真生效 | SELECT `:60` → Scan `:80`（json.Unmarshal）→ 结算星级重算 `computeStars(res.Score, gl.StarTargets)`（`battle.go:647`）、引擎 `starsForScore`（`engine.go:670`）、理论满分 `maxScoreOf`（`battle.go:89-101`） |
| `terrain_config` → `gl.Terrain` | 真生效 | SELECT `:60` → Scan `:83`（json.Unmarshal）→ 引擎构造地形 `NewTerrain(pl)`（`engine.go:454-457`）、结算 `terrain_used` 种类上界（`battle_collections.go:242-255`） |
| `wave_count` | 真生效，但以真实波数为准 | SELECT `:59` → Scan `:75` → `level_authority.go:279-281` 用 `len(ws)` 覆盖表头（注释 `:272-278` 说明避免表头偏小把打满全波的合法战报判成 `wave_exceeded`）→ 结算 `wave_reached` 上界（`battle.go:446-447`）；断言 `TestPlayerLevelWaveCountMatchesActualWaves` |
| `difficulty` | 读了，但只用于**展示**，不进引擎/replay_hash | SELECT `:60` → Scan `:76` → 下发玩家侧（`level_authority_test.go:112,131`）→ 消费点只有 `stage.vue:131/191/274`「难度 N‰」+ 难度折线（`526-612`）、`share.go:29/63/104` 分享卡片。引擎战斗/结算路径（`engine*.go`、`battle.go`、`recompute_engine.go`、`replay.go`）零命中；replay_hash 的 A 段只有 7 项攻方系数（`replay.go:244-279`），无 difficulty |

## difficulty 为什么不进引擎（设计决定，非缺陷）

- `replay_hash` 前缀 = `L{id}|A{7 项}|S{段}|X{extra}`，注释明确「多写一项会让**所有历史战报**失配」（`replay_hash_contract_test.go:346-369`）。把 difficulty 接进哈希 = 破坏全部历史战报。
- PRD 侦察 `docs/work/cross/research/2026-12-14-next-evolution/04-laiyipao-opportunities.md:56-57`：难度是公式产物，真实难度由全局缩放决定；没有逐关旋钮。建议新增 per-level override 时**默认全空以保持哈希不变**。
- 真实难度由 `base_hp` / `waves` / `armor_permille` / `element_cap` 等派生字段决定（`levelgen.go:434-472` 的 `GenerateLevel` 难度曲线），difficulty 只是这条曲线的**可视化标签**。
- 既有契约测试 `TestLevelOverrideNumericFieldsReachPlayer`（`level_authority_test.go:83-143`）已钉死 difficulty=4321 override 能到达 `PlayerLevel` 与 `/config.levels[]`——即"后台改 difficulty 玩家侧可见"成立，但"可见"是展示层可见，不是战斗层生效。两者不矛盾。

## 本次改动（写清契约 + 可证伪测试）

1. `domain/levelgen.go:125-132`：给 `GeneratedLevel.Difficulty` 字段补注释，写明它是展示趋势标签、不进引擎与 replay_hash、为何不能接进去、指向新测试。
2. `domain/replay_hash_contract_test.go` 新增 `TestDifficultyIsDisplayOnlyNeverEntersHash`：构造 probe engine，改 `Cfg.Level.Difficulty` 后断言 `ReplayHash()` 不变。

### 注入反证（证明测试可证伪）

- 基线 SHA256（`domain/replay.go`）：`06D5E195205D8BB0B2BE0C8037826AAACA61CD2342EC5DCC4D1E916857502E8F`
- 注入：在 `ReplayHash()` 前缀临时加 `|D{Difficulty}` → 测试 RED：`replay_hash_contract_test.go:425: 改了 difficulty 后哈希变了（56c644d720b1f512 -> 736555d22f692825）`，`INJECT_TEST_EXIT=1`。
- 还原后 SHA256 完全一致，`SHA_MATCH=True`。确认测试咬住的是"difficulty 不进哈希"的契约，而非恰好相等。

## 门禁

| 项 | 结果 |
|---|---|
| `go build ./...` | exit 0 |
| `go vet ./...` | exit 0 |
| `gofmt -l`（改动两文件） | 空（修复字段对齐后） |
| `go test ./internal/domain -run 'Difficulty\|ReplayHash\|LevelOverride\|LevelTable\|ReplayHashAnchor' -count=1` | ok 0.084s |
| `go test ./internal/service -run 'TestLevelOverrideNumericFieldsReachPlayer\|TestLevelTableIsPlayerSource\|TestAdminUpdateLevelDeclaresAppliedToPlayers\|TestPlayerLevelWaveCountMatchesActualWaves' -p 1 -count=1`（一次性 PG migrate+seed） | ok 13.658s |
| `node scripts/check-docs-integrity.mjs` | 58 solutions / 失效 0 / exit 0 |

一次性 PG 容器 `t784pg`（postgres:16-alpine，端口 55438）用完已删除。未碰 `.local.keys`，未 git add/commit/push。

## 后续单（非本任务）

- 审计主表 R9「部分已做」可据本结论更新为「已核：6 字段生效路径明确，无丢弃」；复核段可补一条指向本 note。
- 若产品未来要求 difficulty 真的影响战斗，需作为**破坏性变更**处理：所有历史战报哈希失配，须配套迁移/版本号策略，不可直接接进引擎或哈希。
