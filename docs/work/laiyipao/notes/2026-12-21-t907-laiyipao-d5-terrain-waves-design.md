# D5 按波次轮换地形：设计与可行性（T907）

- 日期：2026-12-21
- 性质：**只读设计**。不改产品行为、不改测试、不 git 操作。
- 决策记录定位：任务书写的 `04-决策记录.md:147` 实际是「批注区」表头；D5 那一行在
  `docs/projects/laiyipao/04-决策记录.md:154`：「**已实施（小步版）** 2026-10-20：每关最多 2 种地形（主种类 + 按种子选的第二种类，同屏共存）；`terrain_used` 上限随之为 2；守卫 `terrain_multi_test.go` 3 条。**按波次轮换未做**（需引擎感知波次，TS+Go 双端）」。

## 1. 现状取证

### Go 侧

| 事实 | 位置 |
|---|---|
| 章节带 `Waves int` 与 `TerrainKind string` | `laiyipao/server/internal/domain/levelgen.go:29-35` |
| 波次结构：`Wave{Index, Spawns []Spawn}`，`Spawn{EnemyID, Count, Interval, Delay}` | 同上 `:96-107` |
| 地形结构：`TerrainPlacement{Kind, X, Y, Param}`（逻辑坐标 0..1000） | 同上 `:109-115` |
| `GeneratedLevel` 同时带 `Terrain []TerrainPlacement` 与 `Waves []Wave` | 同上 `:118-137` |
| 地形判定 `chapterTerrainFor(ch, levelID, levelSeed)`；地形在 `GenerateLevel` 里一次性放置（**关卡级，不是波次级**） | 同上 `:302-329`、`:534` |
| 波次生成 `generateWave(rng, ch, index, total, levelID, isBoss)` | 同上 `:558` |
| 关卡表 `terrain_config JSONB NOT NULL DEFAULT '[]'` | `laiyipao/server/migrations/00002_game_config.sql:16` |
| 运行期权威读表：`terrain_config` 解进 `gl.Terrain`（表权威，D1） | `laiyipao/server/internal/service/level_authority.go:60,71,76,83-84` |
| 客户端 `terrain_used` 上报按「去重后的种类数」封顶 | `laiyipao/server/internal/domain/battle_collections.go:238-275`；`battle.go:196` |
| 现有守卫：每关 ≤2 种、第二种 ≠ 主种类、生成确定性 | `laiyipao/server/internal/domain/terrain_multi_test.go`（3 条） |
| 双端真值机制先例：`cmd/vectors` 从 Go 真相源导出 JSON 给 miniapp 测试，`-check` 供 CI 校验 | `laiyipao/server/cmd/vectors/main.go:17-21,55,161-162`；`main_test.go:32-36` |

### TS 侧

| 事实 | 位置 |
|---|---|
| 地形模块：5 类地形、逻辑坐标 ↔ 定点、`TerrainEffect` | `laiyipao/miniapp/src/game/terrain.ts:1-35` |
| 引擎阶段含 `wave`；事件 `wave_start` / `wave_clear`；`waveIndex`、`beginWave(0)`、按 `cfg.level.waves` 初始化 | `laiyipao/miniapp/src/game/engine.ts:449,535-536,588,722,752-753` |
| 波次进度 HUD 直接读 `cfg.level.waves[waveIndex].spawns` | 同上 `:823-828` |
| `/config` 的 levels 是**摘要**（无 waves）；单关完整数据（含 waves）按需取，战斗页用 `/battle/token` | `laiyipao/miniapp/src/api/client.ts:868-875` |
| chapters 带 `terrain_kind` | 同上 `:140-147` |

结论：**地形是关卡级的一份静态数组，引擎在开局一次性读入**；波次只是刷怪时间表。要做「按波次轮换」，
必须给地形加波次归属，并让引擎在 `beginWave` 时重算生效集合。

## 2. 最小可行方案

### 2.1 数据形状（向后兼容）

`TerrainPlacement` 增加一个**可选**字段：

```go
// Wave 为 nil = 全场生效（旧数据的语义，逐字不变）；非 nil = 只在 0 基的第 N 波生效。
Wave *int `json:"wave,omitempty"`
```

- 旧 `terrain_config` 行没有任何 `wave` ⇒ 解出 `nil` ⇒ 行为与今天逐字相同（**无需 backfill**）。
- 新行可写 `{"kind":"tidal_gate","x":300,"y":400,"param":0,"wave":2}`。
- 若同一坐标想「第 2 波起改成另一种」，就写两条不同 `wave` 的记录并由生效规则决定（见 2.2）。

### 2.2 生效规则（单一权威）

在 Go 的 domain 里加一个纯函数（TS 侧镜像由向量契约保证）：

```go
// ActiveTerrain 返回第 wave 波生效的地形：wave 缺省的全场项 + 恰好属于该波的项。
func ActiveTerrain(all []TerrainPlacement, wave int) []TerrainPlacement
```

规则：`p.Wave == nil || *p.Wave == wave`。越界波号返回全场项（防御；不 panic）。
坐标冲突不在这里解决（同坐标两条不同波 = 有意为之）。

### 2.3 生成器如何感知波次

- `GenerateLevel` 保持现有的关卡级放置（种子决定是否地形、主种类、第二种类）。
- 新增一条**确定性**的波次分配：第二种类只挂到后半段波次（例如 `wave >= total/2`），
  主种类保持全场（`Wave=nil`）。这样每波至多 2 种、整关 union 仍 ≤2 种，`terrain_used`
  上限口径不变。
- 波次分配只用已有 `rng`/`levelSeed`，同输入必同输出（与现有确定性守卫同口径）。
- 表权威不变：生成器写进 `levels.terrain_config`，运行期只读表（D1）。

### 2.4 双端同一真值

沿用 `cmd/vectors` 的既有仲裁者形状：

- Go 新增导出文件 `terrain_wave_vectors.json`：对若干代表关卡（含边界：无地形、单波、末波、越界）给出
  `[{level_id, wave, active: [{kind,x,y,param}]}]`，全部由 `domain.ActiveTerrain` 现算。
- miniapp 的 `consistency.test.ts` 读同一份向量，断言 TS 的过滤器与 Go 逐格相等。
- `go run ./cmd/vectors -check` 在 CI 里防漂移（现状：`main.go` 文档写明 CI 用 `-check`）。

TS 侧实现与 Go 同名同义：`activeTerrain(all, wave)`（`miniapp/src/game/terrain.ts`）。

## 3. 实施步骤

1. **Go domain**：`TerrainPlacement.Wave *int` + `ActiveTerrain` + 单元测试（nil/wave 0/末波/越界）。
2. **生成器**：`GenerateLevel` 给第二种类打 `Wave`（后半段起）；扩展 `terrain_multi_test.go`：
   每波 ≤2 种、union ≤2 种、确定性。
3. **表与 API**：`terrain_config` 原样支持新字段（JSONB，无需迁移）；`level_authority` 零改动
   （仍 `json.Unmarshal` 到 `[]TerrainPlacement`）。
4. **TS engine**：`beginWave(index)` 时 `this.terrain = activeTerrain(cfg.level.terrain ?? [], index)`，
   并重建地形实体；`terrain.ts` 加同名过滤器与类型 `wave?: number`。
5. **契约向量**：`cmd/vectors` 导出 `terrain_wave_vectors.json`；miniapp consistency 测试逐格对比。
6. **回归**：逐关 golden（见 §5）；`balance.probe.test.ts` 的难度读数按产品拍板后重标。

## 4. 风险

| 风险 | 说明 | 缓解 |
|---|---|---|
| 存档兼容 | 进行中的战斗/回放持有旧关卡数据（无 wave 字段） | `nil` = 全场语义，旧数据逐字不变 |
| 旧关卡 backfill | 若要老关卡也轮换，需要重生成 `terrain_config` | 默认**不 backfill**；是否改旧关卡是产品决定（会改玩家已熟悉的难度） |
| 难度分布 | 后半段多一种地形可能显著加压；`balance.probe` 有地形统计 | 先只做「主种类全场 + 第二种类后半段」，并按 golden 重标 |
| 双端漂移 | Go 判断生效集合、TS 渲染/碰撞各自实现 | 向量契约（§2.4）+ 同义函数名 |
| `terrain_used` 校验 | 客户端上报去重种类集合 | union 种类数不变（≤2），上限口径不动 |
| 回放确定性 | 生效地形依赖波次 | 回放按同一关卡数据 + 同一 `ActiveTerrain` 规则重算；回放向量纳入 golden |

## 5. 测试策略

- **Go 单测**：`ActiveTerrain` 边界（nil、0、末波、越界、空数组、同坐标多波）。
- **逐关 golden**：对 100 关输出「每波生效地形清单」的稳定文本，冻结为 golden（改动必须显式 diff）。
- **双端契约**：`terrain_wave_vectors.json` 由 `cmd/vectors` 生成，miniapp consistency 测试逐格比对；
  `-check` 防生成物漂移。
- **引擎行为**：给一个「波 0 只有 A、波 2 多出 B」的关卡，断言 `beginWave(2)` 后 B 实体的效果生效
  （如潮汐闸阻挡），波 0 不生效。
- **难度读数**：`balance.probe.test.ts` 与 `consistency.test.ts` 的 `terrain_level_min` 门槛保持不变，
  新增读数只记录，不在同轮抬门槛。

## 6. 原型（可选，本轮未做）

任务允许「只在测试里写伪实现的契约用例」。本轮**未做**：设计的关键不变量（`ActiveTerrain` 的过滤语义 +
双端向量对拍）已经就是契约本身，伪实现只会重复一遍；等 Go 侧真函数落地时直接用它生成向量更有价值。

## 7. 结论

可行，且能保持「旧数据零迁移、表权威不变、双端一个真值」。最小切片是：
**`Wave *int` 字段 + `ActiveTerrain` 纯函数 + 生成器后半段分配 + beginWave 重算 + vectors 对拍**。
真正需要产品拍板的只有两格：是否给旧关卡 backfill、以及后半段加压的难度口径。
