# 2026-12-19 045 — 后台 level override 编辑交互：盘点与最小闭环（t483）

- 任务：t483「后台 level override 编辑交互：盘点入口缺口并补齐最小闭环」
- attempt：`55478711-a757-4ae6-aa80-0f03ddcafda6`（attempt 3）
- 边界：只改 `laiyipao/server/` 与 `laiyipao/admin/`；不碰 `.local.keys`；未 `git add/commit/push`。

## 1. 盘点：override 字段在后台的入口

权威读取面：`laiyipao/server/internal/service/level_authority.go:58-61` 的 SELECT
（`id, chapter, name, seed, base_hp, wave_count, difficulty, energy_cost, star_targets, terrain_config, is_boss, enabled, updated_at`）。

| 字段 | 后台接口（`PUT /api/v1/admin/levels/:id`） | 后台 UI（本次盘点前） | 玩家侧读取 |
| --- | --- | --- | --- |
| name | 可改（`stats.go:1531-1537`） | 可改 | 是 |
| seed | **无入口**（未知键整单拒绝） | **无入口** | 是（`seed_str`） |
| base_hp | 可改（`:1538-1544`） | 可改 | 是 |
| wave_count | 可改（`:1545-1551`） | 可改 | 是 |
| difficulty | 可改（`:1552-1558`） | 可改 | 是 |
| energy_cost | 可改（`:1559-1565`） | 可改 | 是 |
| star_targets | 可改（`:1566-1621`） | 可改 | 是 |
| terrain_config | 可改（`:1622-1648`） | **只读展示**（`LevelsView.vue` 列表 `terrainText`） | 是 |
| enabled | 可改（`:1649-1655`） | 启停按钮 | 是 |
| is_boss | 可改（`:1656-1662`） | 可改 | 是 |
| chapter | 无入口 | 只读列 | 是（筛选/分组） |

补充证据：

- 后台回执 `AdminLevelRow` 已含 seed，且以**字符串**下发（`laiyipao/server/internal/service/adminapi.go:82,185,242,280`；注释说明 64 位 LCG 值超出 JS 安全整数）。
- 编辑弹窗原先只覆盖 9 个白名单键中的 7 个 + enabled（`laiyipao/admin/src/views/LevelsView.vue:638-676` 旧版）。
- seed 已进入玩家下发链路：`laiyipao/server/internal/service/game.go:64-75`（`NewLevelResp` 用 `gl.Seed`，0 回退生成器，数字 seed 清零），并被 `level_seed_override_test.go` 钉住。

## 2. 判定

- **terrain_config：有接口无 UI → 补 UI。** 接口真实可用：路由 `PUT /levels/:id` 挂 `requireWritable()`（`httpapi/routes.go:367`），服务端做数组/对象形状校验并回读落库行（`stats.go:1622-1648`, `:1719-1723`），既有 `TestLevelPatchAcceptsEmptyJSONArrays` 覆盖空数组/对象数组。
- **seed：无接口 → 判定「真需要」，补最小接口 + UI。** 理由：它是 `level_authority` 的权威字段且玩家可见；后台契约本来就是字符串；不给入口时唯一改法是用迁移/直接 SQL（`docs/work/laiyipao/notes/2026-12-19-043-level-seed-override-chain.md:29` 明说）。64 位值必须按字符串传输，不能走 JSON number。
- **chapter：不改。** 它是结构性分组字段，任务点名的 override 字段里没有它；只读列已能满足筛选/查看。

## 3. 实现

服务端：

- `laiyipao/server/internal/service/stats.go:1538-1555`：新增 `case "seed"`。只接受十进制 int64 字符串（或内部调用传 `json.Number`）；HTTP body 解出的 `float64` 明确拒绝并说明原因（到服务端前已失精）。0 允许（语义是回退生成器值）。

后台前端：

- `laiyipao/admin/src/api/index.ts:142-155`：`AdminLevelPatch` 增加 `seed`；`TerrainPlacement` 加入 `@/api` 的导出。
- `laiyipao/admin/src/views/LevelsView.vue`
  - `:220` `terrainEditText`、`:226` 打开弹窗回填 seed 与地形 JSON；
  - `:267` `parseSeed`（正则 + BigInt 范围校验，原字符串原样提交）、`:276` `parseTerrainConfig`（JSON + 对象数组 + kind/x/y/param 校验）；
  - `submitEdit` 本地校验后再提交 `seed` 与 `terrain_config`；
  - `:700` 种子输入、`:724` 地形配置 textarea。

## 4. 测试

服务端（新增 `laiyipao/server/internal/service/admin_level_seed_test.go`）：

- `TestAdminUpdateLevelSeedStringAccepted`：`"1234567890123456789"`（> 2^53）写入并回读；
- `TestAdminUpdateLevelSeedRejectsJSONNumber`：`float64(42)` 整单拒绝、错误提到「字符串」、库值不变；
- `TestAdminUpdateLevelSeedRejectsMalformed`：`"12x"`、`""`、溢出值、`nil`、`true` 全部拒绝。

RED（实现前）原文：

```
--- FAIL: TestAdminUpdateLevelSeedStringAccepted
    admin_level_seed_test.go:32: seed 字符串应被接受：输入非法: 这些字段没被接受，整单未执行：seed（不在可更新字段的白名单里）
--- FAIL: TestAdminUpdateLevelSeedRejectsJSONNumber
    admin_level_seed_test.go:58: 错误应说清要用字符串，实际 输入非法: … seed（不在可更新字段的白名单里）
```

GREEN：`go test ./internal/service/ -run 'TestAdminUpdateLevel' -count=1` → `ok`。

后台前端（`laiyipao/admin/tests/LevelsView.test.ts`）：

- 新增 4 例：回填 + 提交字符串 seed/解析后的地形；地形非法 JSON 本地拦下；地形非对象数组本地拦下；种子非 int64 字符串本地拦下；
- 更新既有「提交整行」期望对象（增加 seed/terrain_config），并把夹具默认 seed 从 `'s1'` 改为十进制字符串 `'123456789'`（原值不是合法的 64 位种子，会让新校验先失败）。

RED：`5 failed | 38 passed (43)`；GREEN：`Tests 43 passed (43)`；全量 `93 files / 1034 passed | 2 skipped`。

### 注入反证（服务端）

把 `set("seed", n)` 临时改成 `set("seed", n+1)`：

```
--- FAIL: TestAdminUpdateLevelSeedStringAccepted
    admin_level_seed_test.go:35: 回执 seed 应为 1234567890123456789，实际 "1234567890123456790"
    admin_level_seed_test.go:39: 库里 seed 应为 1234567890123456789，实际 1234567890123456790
```

字节级还原后 `stats.go` SHA256 前后一致：`554E9B62108673B953B7615113313E576D5FBE21D0DF7EF574C9A46030542790`。

## 5. 门禁

| 门禁 | 结果 |
| --- | --- |
| `gofmt -l`（改动 Go 文件） | 无输出 |
| `go vet ./...` | EXIT=0 |
| `go test ./internal/service/ -run 'TestAdminUpdateLevel'` | ok（14.0s） |
| `go test ./internal/httpapi/ -run 'TestLevelPatch|TestLevelUpdateResponseMatchesListRowShape|TestAdminLevel…'`（一次性 PG，迁移+种子） | ok |
| `pnpm type-check`（admin） | EXIT=0 |
| `pnpm test`（admin 全量） | 93 files，1034 passed，2 skipped |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（58 份 solutions、67 个 module 路径，失效 0） |

## 6. 备注

- 一次性验证库 `lai_t483_pg` 建在既有测试 PG 容器上，验证后已删除。
- 工作树里 `oa4rust/frontend/apps/desktop/src/views/ContentReviewView.vue` 等是其他成员的并行改动，未触碰。
