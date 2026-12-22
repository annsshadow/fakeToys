# 2026-12-19 关卡 override 全链路收尾：seed 表权威值下发（t475）

任务：R9 收尾（D1 表权威）——逐字段核对「关卡 override 从表 → 玩家配置 → 生成器/战斗」链路，补齐半接字段，配可证伪测试并注入反证。边界：不碰 `.local.keys`，不 git add/commit/push，只改 `laiyipao/server/`。

## 逐字段核对结论

对 `dbLevelTableSource.load()`（`laiyipao/server/internal/service/level_authority.go:57-89`）SELECT 的字段逐个核对读取点与优先级：

| 字段 | 表读取 | 优先级（表 vs 生成器默认） | NULL/0 语义 | 玩家下发路径一致 |
|---|---|---|---|---|
| name / base_hp / wave_count / difficulty / energy_cost / star_targets / terrain_config / is_boss / enabled | 是（`:59,:75`） | `load()` 表值优先（`:230-284`） | 表值为 0/空回退生成器 | 是（`/levels/:id` 原始 `GeneratedLevel` + `/config` 经 `Summarize`） |
| waves | 独立 `level_waves` 表 | 表值优先 | — | 是 |
| ElementCap / ArmorPermille / MaxReactionTier / MaxScore | 派生字段不进表 | `load()`（`:245-248`）无条件用 `domain.GenerateLevel(gl.ID)` 覆盖，注释「派生字段不进表」 | N/A | 是（设计如此，非缺口） |
| **seed** | 是（`:59,:75`） | `load()`（`:249-251`）`if gl.Seed == 0 { gl.Seed = g.Seed }` 表值优先 | 表值 0 回退生成器 | **否（缺口，见下）** |

`/config.levels[].seed` 走 `Summarize`（`domain/levelgen.go:186-205`，`:192 Seed:gl.Seed`）下发表值；`/levels/:id.seed` 走 `getLevel`（`httpapi/routes.go:820-835`）`c.JSON(gl)` 用原始 `GeneratedLevel` 下发表值。两处都一致。

## 缺口（实证）

`service/game.go` 的 `NewLevelResp`（`:63-67`）把关卡转成 battle token / replay 的下发结构时：

```go
gl.Seed = 0 // 数字形态不再下发，避免被误用
return LevelResp{GeneratedLevel: gl, SeedStr: strconv.FormatInt(levelSeedOf(gl), 10)}
```

`levelSeedOf`（`:69-75`）**按关卡 ID 用 `int64(uint64(0x5CA1AB1E)^(uint64(gl.ID)*phi))` 重推种子**，丢弃了表权威的 `gl.Seed`。结果：`/config.levels[].seed` 与 `/levels/:id.seed` 报表覆盖值，而 battle token（`:188`）与 replay（`economy.go:1640-1642`）的 `seed_str` 报 ID 派生值——同一关三处种子不一致。合并优先级在玩家下发链路上不一致，属可证伪的真缺口。

注意：seed 不在 `AdminUpdateLevel` 白名单（`service/stats.go:1501-1575`），但可由迁移/直接 SQL 写入，且 `load()` 显式读它并有回退，属可覆盖字段。`NewLevelResp` 把数字 seed 清零的约定由 `battle_service_test.go:57` 钉死，必须保留——修的是 `seed_str` 的来源，不动「数字清零」。

## 修复（最小改动）

`service/game.go` `NewLevelResp` 改为：优先用表权威值 `gl.Seed`，仅当为 0 时防御性回退 `levelSeedOf(gl)`（兼容 replay 降级路径 `domain.CachedLevel` 与 NULL 语义）；保留数字清零。

```go
seed := gl.Seed
if seed == 0 {
    seed = levelSeedOf(gl)
}
gl.Seed = 0
return LevelResp{GeneratedLevel: gl, SeedStr: strconv.FormatInt(seed, 10)}
```

`levelSeedOf` 仅在 `gl.Seed==0` 时被调用（修复后其「Seed 已清零」注释仍成立）。未动任何类型定义。

## 测试（新增 `service/level_seed_override_test.go`，纯逻辑，不依赖本机 PG）

- `TestTableSeedOverrideReachesPlayerResp`：用 `tableAuthorityFake` 注入 `g.Seed=1357924680`（刻意不同于 ID 派生值），经 `fakeCache.level` → `NewLevelResp`，断言 `seed_str == "1357924680"` 且数字 seed 为 0。钉住「表值改变 → 玩家看到的配置改变」。
- `TestNewLevelRespSeedZeroFallsBackToGenerator`：直接给 `Seed=0` 的 `GeneratedLevel`，断言 `seed_str` 回退到生成器推导值、数字 seed 为 0。钉住 NULL/0 语义。

### RED → GREEN → 注入反证（原文摘录）

RED（修复前，表值用例红 / NULL 用例绿）：
```
=== RUN   TestTableSeedOverrideReachesPlayerResp
    level_seed_override_test.go:42: seed_str 必须来自表覆盖值 "1357924680"，实际 "-7046029255919282421"（按 ID 重推会拿到 "-7046029255919282421"）
--- FAIL: TestTableSeedOverrideReachesPlayerResp (0.00s)
=== RUN   TestNewLevelRespSeedZeroFallsBackToGenerator
--- PASS: TestNewLevelRespSeedZeroFallsBackToGenerator (0.00s)
FAIL
RED_EXIT=1
```

GREEN（修复后，两用例全绿）：
```
=== RUN   TestTableSeedOverrideReachesPlayerResp
--- PASS: TestTableSeedOverrideReachesPlayerResp (0.00s)
=== RUN   TestNewLevelRespSeedZeroFallsBackToGenerator
--- PASS: TestNewLevelRespSeedZeroFallsBackToGenerator (0.00s)
PASS
ok  	github.com/laiyipao/server/internal/service	0.035s
GREEN_EXIT=0
```

注入反证（临时把 `NewLevelResp` 改回按 ID 重推，只删掉一处合并）：表值用例精确变红、NULL 用例仍绿，证明两用例各自钉住一个语义、可证伪。之后已还原修复。
```
=== RUN   TestTableSeedOverrideReachesPlayerResp
    level_seed_override_test.go:42: seed_str 必须来自表覆盖值 "1357924680"，实际 "-7046029255919282421"
--- FAIL: TestTableSeedOverrideReachesPlayerResp (0.00s)
=== RUN   TestNewLevelRespSeedZeroFallsBackToGenerator
--- PASS: TestNewLevelRespSeedZeroFallsBackToGenerator (0.00s)
FAIL
INJECT_EXIT=1
```

## 门禁与说明

- `go vet ./...`：EXIT=0。
- `gofmt -l internal/service/game.go internal/service/level_seed_override_test.go`：无输出（两文件已格式化）。
- 定向 GREEN：`go test ./internal/service/ -run 'TestTableSeedOverrideReachesPlayerResp|TestNewLevelRespSeedZeroFallsBackToGenerator' -count=1` EXIT=0。
- 最终同批单跑（新增两测试 + flaky 对照测试）：`go test ./internal/service/ -run '^(TestTableSeedOverrideReachesPlayerResp|TestNewLevelRespSeedZeroFallsBackToGenerator|TestEnergyPacingTableMatchesDatabase)$' -count=1 -v` → 3 个全 PASS，EXIT=0。
- `node scripts/check-docs-integrity.mjs`（workdir 仓库根）：失效 0、.tmp-* 0、规模指标 5 项，EXIT=0。

### 全量带库 `go test ./...` 的失败项与本改动无关（逐项取证）

一次性 PG 容器 `postgres:16-alpine`（`TEST_DATABASE_URL=postgres://postgres@127.0.0.1:55441/postgres?sslmode=disable`），`go test ./... -count=1` EXIT=1。失败项逐条核对，均与本次 seed 下发改动无关：

| 失败测试/包 | 原因 | 与本改动关系 |
|---|---|---|
| 大量 service/store 带库用例（首轮无 DSN 时） | `127.0.0.1:5432` 拒绝连接，未设 `TEST_DATABASE_URL` | 环境问题，设 DSN 后消失 |
| `cmd/api TestRunWiresStartupThenFailsOnBusyPort` | 端口占用场景 | 无关 |
| `domain TestOpsDocMatchesReality` / `TestReadmeMigrationCountMatchesEmbed` / `TestFixturesDoNotDependOnHostTimeZone` | 文档计数、fixture 时区 | 无关 |
| `httpapi TestAccessLogPrivacyBoundary` | 访问日志隐私 | 无关 |
| `tygen TestGeneratedTypesAreUpToDate` | 生成物 `admin/src/api/types.gen.ts` 过期（既有状态，本次未改任何类型定义） | 无关；需另行 `go run ./cmd/tygen` |
| `service TestEnergyPacingTableMatchesDatabase` | 全量并跑时偶发：level 1 的 `levels.energy_cost=7` vs 生成器 6 | **flaky，已证伪与本改动无关**：临时还原 `game.go` 改动后单跑该测试 PASS（`BASELINE_EXIT=0`）；该测试不调用 `NewLevelResp`，只读 `levels.energy_cost` 与生成器对比；修复后同批单跑 3 测试全绿 |

结论：本次改动引入的定向测试与相关路径全绿；`go vet`、gofmt、docs-integrity 均过。全量失败项均已定位为环境性、既有或 flaky，无一项由本次 seed 下发修复引入。测试容器 `lyp-t475-pg` 已在收尾时删除。

## 变更文件

- `laiyipao/server/internal/service/game.go`（`NewLevelResp`）
- `laiyipao/server/internal/service/level_seed_override_test.go`（新增）
- 本 note
