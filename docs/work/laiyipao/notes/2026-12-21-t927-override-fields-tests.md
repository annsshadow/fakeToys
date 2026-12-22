# laiyipao override 其它字段的专项测试闭环（t927）

- 日期：2026-12-21
- 任务：t927（t913 续）
- 结论：`AdminUpdateLevel` 白名单 11 个字段**都有类型/范围校验**；但发现 `terrain_config` 只校验「元素是对象」、不校验对象内字段，坏形状会毒化整张关卡表 —— 已修最小校验并加测试。其余字段补齐「预热缓存→后台改→回执/PlayerLevel/LoadGameConfig 三处一致」测试；`difficulty`（t913）与 `wave_count`（表头语义）已有专项覆盖，写明跳过。

## 1. 取证：AdminUpdateLevel 白名单（stats.go:1501）

| 字段 | 分支 | 类型 / 校验 | 读路径（level_authority.go load） |
|---|---|---|---|
| name | `stats.go:1531` | 非空 string | `gl.Name` / LevelSummary.Name |
| seed | `:1538` | 仅十进制 string 或 json.Number→int64；float64 拒绝（64 位 LCG 超 JS 安全整数） | `gl.Seed` |
| base_hp | `:1556` | 正整数（`v <= 0` 拒） | `gl.BaseHP` |
| wave_count | `:1563` | 1..50 | 只是表头；玩家波次以 `level_waves` 为准 |
| difficulty | `:1570` | 正整数 | `gl.Difficulty`（仅展示标签，不进战斗/哈希） |
| energy_cost | `:1577` | 0..100 | `gl.EnergyCost` |
| star_targets | `:1584` | null 或非负整数数组 | `gl.StarTargets` |
| terrain_config | `:1640` | null 或对象数组；**本轮前不校验对象内字段** | `gl.Terrain` |
| enabled | `:1676` | bool | `/config` 列表过滤 |
| is_boss | `:1683` | bool | `gl.IsBoss` |

- 未知键拒绝；任一字段非法 → `ErrBadInput`，整单不执行。
- 事务：`UPDATE levels SET %s, updated_at = now() WHERE id = $1`（`:1706`，改前快照进审计，同事务写审计）；提交后 `InvalidatePlayerLevels()`（`:1733`），再 `AdminLevelRow` 回读。
- 读路径 `level_authority.go:57-89`：`star_targets`/`terrain_config` 任一关反序列化失败 → 整个 load 报错 → 玩家 `/config` 与 `/levels/:id` 全部 500。

## 2. 覆盖矩阵

| 字段 | 既有覆盖 | 本轮处理 |
|---|---|---|
| name | 多字段冷读测试（level_authority_test.go:83-143）、回执声明测试 | 补预热三处一致 |
| seed | admin_level_seed_test.go（回执+落库，无玩家读） | 补预热三处一致 |
| base_hp | 冷读多字段测试 + 战斗/结算/回放权威测试 | 补预热三处一致 |
| energy_cost | 冷读多字段测试、battle_abandon_test | 补预热三处一致 |
| star_targets | 冷读多字段测试、r96 null 还原 | 补预热三处一致 |
| terrain_config | 冷读多字段测试、r96 null 还原 | 补预热三处一致 + 形状契约测试 |
| is_boss | 只有拒绝矩阵与 admin_service_test 落库 | 补预热三处一致 |
| enabled | level_enabled_authority_test.go（绕过 admin 直接 UPDATE） | 补「走 admin 端点 + 停用后从 /config 消失」 |
| difficulty | admin_level_difficulty_override_test.go（t913 预热测试） | 跳过（已覆盖） |
| wave_count | level_wave_count_authority_test.go、regenerate_levels_test.go | 跳过（表头语义） |

新增 `laiyipao/server/internal/service/admin_level_override_fields_test.go`：

- `TestAdminUpdateLevelWhitelistedFieldsReachPlayerAfterCacheWarm`：8 个子用例（name/seed/base_hp/energy_cost/star_targets/terrain_config/is_boss/enabled），每个独立 scratch 库，**先预热** `PlayerLevel(1)` 与 `LoadGameConfig`，再改值，断言回执、玩家详情、`/config` 摘要三处一致（enabled 断言从列表消失、在途详情仍可读）。
- `TestAdminUpdateLevelTerrainConfigMustMatchReadContract`：`{"kind":123}` 与 `x=1.5` 必须 `ErrBadInput`，且拒绝后 `PlayerLevel` 地形不变（坏形状没落库）。

## 3. 发现与修复：terrain_config 元素形状（stats.go）

- 问题：旧校验只看元素是否为 `map[string]any`。`{"kind":123}` 或 `x=1.5` 会被存进 jsonb，随后 `load()` 反序列化到 `[]domain.TerrainPlacement` 失败，**所有玩家**的 `/config` 与 `/levels/:id` 一起 500。属于「白名单允许但校验缺失」的静默毒化。
- 修复：`stats.go:1666-1674` 在 `json.Marshal` 后按读路径同一契约试读 `[]domain.TerrainPlacement`，失败即 `reject`（`:1672`「元素字段必须符合 TerrainPlacement：kind 字符串，x/y/param 整数」），不落库。
- 未修但记录：`toInt64`（`:1983-1996`）对 float64 直接截断（`1.9`→`1`）；`difficulty` 没有 int4 上限（传 3e9 会在 UPDATE 时报数据库错误 → 500）。后者是 loud failure，不是静默错数据，故本轮不改。

## 4. 注入反证（terrain_config）

- 注入：把 `stats.go:1675` 的 `set("terrain_config", raw)` 换成 `_ = raw`。
- 精确红（只有 terrain_config 子用例）：
  `admin_level_override_fields_test.go:159: AdminUpdateLevel(terrain_config) 失败：输入非法: 没有可更新的字段`
- 还原后 SHA256 与改前一致：
  `0EC2C8D194480867ECE4BF2A022CA97A671CC94FB4E36C6B595596E63C437338`，子用例重新 `ok`。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `gofmt -l`（改动文件） | 无输出 |
| `go vet ./...` | exit 0 |
| `go test ./internal/service -run 'TestAdminUpdateLevel(WhitelistedFieldsReachPlayerAfterCacheWarm\|TerrainConfigMustMatchReadContract)'` | PASS（29.8s） |
| `go test ./... -p 1 -timeout 30m` | exit 0：21 包 ok、5 个无测试文件（service 936.3s、httpapi 574.8s、store 124.1s） |
| `pnpm exec vitest run tests/LevelsView.test.ts`（admin） | 45 passed |
| `pnpm type-check` / `pnpm type-check:test`（admin） | exit 0 / exit 0 |
| `node scripts/check-docs-integrity.mjs` | exit 0（58 份 solutions，失效 0） |

## 6. 说明

- 维护库 `postgres` 保持空库（全量套件里的 cmd/api 引导管理员用例依赖这一点）。
- 未触碰 `.local.keys`，未做任何 git 操作。
