# 2026-12-20 laiyipao R9 override 生效链路核对 + R11 文档同步（t576）

> 来源：审计 `docs/work/laiyipao/audits/2026-12-15-001-prd-remaining-recon.md` 主表 R9（部分已做）与 R11（文档同步 P2）。
> 性质：只读核对 + 补一条端到端断言；不改业务逻辑、不提交 git、不碰 `.local_keys`。

## 1. 结论（先说结果）

| 项 | 审计快照（12-15） | 本次实测 | 处置 |
|---|---|---|---|
| R9 override 数据层 → levelgen 消费 | 部分已做（4 数值字段可覆盖，敌人配比/波次间隔无逐关旋钮） | **已生效**：5 个数值 override 字段（base_hp/difficulty/energy_cost/star_targets/terrain_config）全链路到玩家 `/config` 与 `PlayerLevel` | 非缺陷；补一条端到端断言钉死全字段 |
| R11 文档同步 | 真缺陷 P2（未做） | **已同步**：`04-决策记录.md:44-49` 追加推翻说明（改走 (a) 表权威）、`:150` 批注已改；04 机会报告 `:114` 已标「已拍板并实施 (a)」 | 无需再改（note 032 已判「已做」，本次复核确认） |

## 2. R9 只读核对证据（为什么会生效）

- `laiyipao/server/internal/service/level_authority.go:57-89` `dbLevelTableSource.load()` 的 SELECT 含 `id/chapter/name/seed/base_hp/wave_count/difficulty/energy_cost/star_targets/terrain_config/is_boss/enabled/updated_at`；`starRaw`/`terrainRaw` 经 `json.Unmarshal` 进 `StarTargets`/`Terrain`。
- `level_authority.go:240-253` 从 `row.GeneratedLevel` 取 `gl`，**只用生成器补派生字段**（`:246-248` ElementCap/ArmorPermille/MaxReactionTier/MaxScore；`:249-251` Seed==0 时补 g.Seed），**不覆盖**表里的数值 override。波次 spawns 从 `level_waves` 表读（`:255-282`），`:279-281` 用 `len(ws)` 覆盖 WaveCount（表头只是装饰，真实波次为准）。
- 玩家链路全走表快照：`PlayerLevel`（`:350`）、`PlayerLevelPlayable`（`:370`）、`levelLookup`（`:327`）。
- `service.go:1714-1770` `gameConfig` 用 `summaryLevelsWithGen` 读表摘要；仅当读库失败且无缓存才退回生成器 `staticConfig`（`GenerateAllLevels`）——这是「绝不失败」的降级点，非缺陷。
- `laiyipao/server/internal/domain/levelgen.go:434-474` `GenerateLevel` 是纯函数公式，只在派生字段与降级路径使用，不覆盖表 override 值。
- 既有守卫已覆盖：单字段 override（`level_authority_test.go`、`TestLevelTableIsPlayerSource`）、波次为准（`level_wave_count_authority_test.go`）、开战/结算/回放表权威（`level_authority_battle_test.go`）、seed override（`admin_level_seed_test.go`）、enabled（`level_enabled_authority_test.go`）。**缺口**：没有一条把全部数值 override 字段一起断言到玩家的端到端测试。

## 3. 补的端到端断言（GREEN）

`laiyipao/server/internal/service/level_authority_test.go` 新增 `TestLevelOverrideNumericFieldsReachPlayer`（`openScratchService` 一次性库）：

1. `AdminUpdateLevel(ctx, 1, patch)` 写 `base_hp=765432`、`difficulty=4321`、`energy_cost=17`、`star_targets=[111,222,333]`、`terrain_config=[{kind:oil_drum,x:100,y:200,param:30}]`（patch 形状遵循 `stats.go:1617-1666` 的 JSON 校验：数组元素为 `float64`、map 为 `map[string]any`）。
2. 断言 `PlayerLevel(1)` 与 `LoadGameConfig().Levels[0]` 的 BaseHP/Difficulty/EnergyCost/StarTargets/Terrain 全等于 override。
3. 末尾断言生成器默认值 `domain.GenerateLevel(1)` 与 override 全不同——防「本来就相等」的假绿。
4. `wave_count` 由既有 `TestPlayerLevelWaveCountMatchesActualWaves` 覆盖（表头装饰、真实波次为准），本测试不重复。

**GREEN 输出**（一次性 PG `t576pg:55476`，migrate+seed 均 exit 0）：

```
--- PASS: TestLevelTableIsPlayerSource (3.44s)
--- PASS: TestAdminUpdateLevelDeclaresAppliedToPlayers (2.78s)
--- PASS: TestLevelOverrideNumericFieldsReachPlayer (2.98s)
--- PASS: TestPlayerLevelWaveCountMatchesActualWaves (3.10s)
PASS
ok  github.com/laiyipao/server/internal/service  14.605s
TEST_EXIT=0
```

## 4. 注入反证（可证伪）

临时把 `level_authority.go:241` 的 `gl := row.GeneratedLevel` 改成 `gl := domain.GenerateLevel(row.ID) // INJECT: 强制回退生成器`，`TestLevelOverrideNumericFieldsReachPlayer` 立即 RED：

```
--- FAIL: TestLevelOverrideNumericFieldsReachPlayer (3.06s)
    level_authority_test.go:110: PlayerLevel base_hp=1000，期望 override 765432
    level_authority_test.go:113: PlayerLevel difficulty=1000，期望 override 4321
    level_authority_test.go:116: PlayerLevel energy_cost=6，期望 override 17
    level_authority_test.go:119: PlayerLevel star_targets=[11941 16916 19503]，期望 [111 222 333]
    level_authority_test.go:122: PlayerLevel terrain=[{oil_drum 881 771 9}]，期望 [{oil_drum 100 200 30}]
    level_authority_test.go:132/135: /config.levels[1] 数值未反映 override
FAIL  github.com/laiyipao/server/internal/service  6.040s
INJECT_TEST_EXIT=1
```

原子还原后 SHA256 前后一致：`C2F02DF8D9FA84FEC3A118E9AAD9DEC8326401B73882485EDF264E53AC969AD5`（`SHA_MATCH=True`）。`git diff` 确认仅 `level_authority_test.go` 改动，无 `level_authority.go` 残留。

> 教训：`.NET [System.IO.File]` 静态方法不认 PowerShell 的 `Set-Location`，注入脚本必须用绝对路径，否则锚点找不到且 finally 保护下不产生脏状态。

## 5. R11 文档同步复核

逐项复核（均为「已同步」，无需再改）：

- `docs/projects/laiyipao/04-决策记录.md:44-49`：有「2026-12-15 追加（推翻上述推荐，不改写原文）……最终改走 (a) `levels` 表权威」完整段；`:150` 批注区已标「已实施 (b)；2026-12-15 推翻改走 (a) 表权威」。
- `docs/work/cross/research/2026-12-14-next-evolution/04-laiyipao-opportunities.md:114`：已标「2026-12-15 已拍板并实施 (a)」。
- `docs/work/laiyipao/notes/2026-12-19-032-prd-remaining-r5-r10-r11-recon.md:60-64`：已判 R11「已做，无需再改」。
- 审计 `2026-12-15-001-prd-remaining-recon.md:38` 的「真缺陷 P2（未做）」是 12-15 历史快照，`:111` 的 12-16 复核表已记「已同步 `1e5f821f5`」；本次不改审计原文（保留留痕），仅在本 note 记录复核结论。

## 6. 门禁

| 命令 | 结果 |
|---|---|
| `go build ./...` | exit 0 |
| `go vet ./...` | exit 0 |
| `gofmt -l internal/service/level_authority_test.go internal/service/level_authority.go` | 无输出，exit 0 |
| 定向带库测试 `TestLevelOverrideNumericFieldsReachPlayer` + 3 条 R9 既有守卫 | ok 14.605s，exit 0 |
| 注入反证 | 预期 RED，exit 1，还原 SHA 一致 |
| `node scripts/check-docs-integrity.mjs` | 58 份 solutions / 58 有 module / 67 module 路径 / 51 正文路径 / 18 互链，失效 0；exit 0 |

## 7. 环境与清理

- 一次性 PG：`docker run --name t576pg postgres:16-alpine -p 55476:5432`，建库 `laiyipao`，`go run ./cmd/migrate` + `./cmd/seed`（关卡 100/技能 42/敌人 22）均 exit 0；用完 `docker rm -f t576pg` 删除。
- 连接串仅用 loopback + dummy 口令（`postgres://postgres:pass@127.0.0.1:55476/...`），无真实地址/密钥，符合 AGENTS.md 脱敏约束。
- 变更文件：`laiyipao/server/internal/service/level_authority_test.go`（新增 1 条测试 + `reflect` import）；本 note。未改业务源码、未 git add/commit/push。
