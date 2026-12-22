# laiyipao override 后台可写闭环：difficulty（t913）

- 日期：2026-12-21
- 任务：t913（实施单，承接 t909 取证）
- 结论：**difficulty 的后台写入口与前端表单本来就存在**（t909 的「只能写 wave_count」结论已过时）；本轮生产代码零改动，补齐了 difficulty 专项服务测试与前端载荷测试，并完成注入反证。

## 1. 取证（file:line）

t909 note 的结论只基于 `adminapi.go` 的 grep，漏掉了 `stats.go` 的通用更新入口。

### 后台写（已存在）

- `laiyipao/server/internal/service/stats.go:1501`
  `func (s *Service) AdminUpdateLevel(ctx context.Context, levelID int, patch map[string]any, audit ...AdminAuditCtx) (AdminLevelView, error)`
- 白名单：`stats.go:1570-1576`（`difficulty` 分支：`toInt64` + 必须为正整数，然后 `set("difficulty", v)`）；未白名单字段整体拒绝（`没有可更新的字段` / `输入非法`）。
- 事务：同一 `tx` 内 `UPDATE levels SET ... , updated_at = now() WHERE id = $1`（`stats.go:1697-1712`），同事务写审计（`stats.go:1713-1716`）。
- 写后失效缓存：`stats.go:1724` `s.InvalidatePlayerLevels()`，再 `AdminLevelRow` 回读（`stats.go:1737`）。
- HTTP 入口：`laiyipao/server/internal/httpapi/admin_levels.go`（`PUT /admin/levels/:id`，鉴权与错误映射沿用 admin 中间件）。

### 玩家读

- `laiyipao/server/internal/service/level_authority.go:58-61` SELECT 含 `difficulty`，扫描 `:75-77`；`PlayerLevel` `:350`，`InvalidatePlayerLevels` `:386`。
- 仓库里没有名为 `LoadGameLevels` 的函数；与任务书等价的入口是 `PlayerLevel` + `LoadGameConfig`（config 汇总）。

### 后台读 / 波次写（t909 已取证，复核一致）

- `adminapi.go:75` AdminListLevels、`:231` AdminLevelRow、`:342` AdminUpdateLevelWaves（`UPDATE wave_count` `:463`，`:476` 失效缓存）、`:497` AdminRebuildLevelWaves（`:533`、`:549` 失效缓存）。

### 前端

- `laiyipao/admin/src/views/LevelsView.vue`：`editForm` `:210`、`openEdit` `:229`、校验 `:321`（`难度系数必须是正整数`）、提交载荷 `:331-341`（整行 patch）、列表 `:639-640`、输入框 `:713`。

## 2. 本轮改动（仅测试）

- 新增 `laiyipao/server/internal/service/admin_level_difficulty_override_test.go`
  `TestAdminDifficultyOverrideReachesPlayerAfterCacheWarm`：
  1. 先 `PlayerLevel(1)` 预热玩家缓存，断言默认 difficulty 不是 4321/8765；
  2. `AdminUpdateLevel` difficulty=4321 → 断言回执、`PlayerLevel`、`LoadGameConfig` summary 都是 4321；
  3. 再改 8765 → 断言 `PlayerLevel` 读到新值（咬住写后失效，而非仅冷缓存）。
- `laiyipao/admin/tests/LevelsView.test.ts`（P5-3 describe 内新增）：
  - 「难度改动随整行载荷提交，并用返回值回显」：`editForm.difficulty=2500` → `updateLevel` 收到 `objectContaining({ difficulty: 2500 })`，行数据回显；
  - 「难度非正：本地拦下、不提交并说清原因」：difficulty=0 → 未调用 `updateLevel`，提示含 `难度系数必须是正整数`。

## 3. 先红后绿与注入反证

- 绿：定向 `go test ./internal/service -run TestAdminDifficultyOverrideReachesPlayerAfterCacheWarm -count=1` → PASS（3.34s，需要 TEST_DATABASE_URL）。
- 注入：临时注释掉 `stats.go:1576` 的 `set("difficulty", v)`。
  - 红：`admin_level_difficulty_override_test.go:41: AdminUpdateLevel(difficulty=4321) 失败：输入非法: 没有可更新的字段`。
  - 还原：`stats.go` SHA256 改前/改后一致：
    `554E9B62108673B953B7615113313E576D5FBE21D0DF7EF574C9A46030542790`。

## 4. 门禁

| 命令 | 结果 |
|---|---|
| `gofmt -l`（新增 go 文件） | 无输出 |
| `go vet ./...` | 通过（无输出） |
| `go test ./internal/service`（定向新用例） | PASS |
| `go test ./...`（server 全量） | 见下 |
| `pnpm exec vitest run tests/LevelsView.test.ts`（admin） | 45 passed |
| `pnpm type-check`（admin） | 通过 |
| `pnpm type-check:test`（admin） | 通过 |
| `node scripts/check-docs-integrity.mjs`（根目录） | 通过 |

全量 `go test ./...` 说明（如实记录）：
- 第一次在测试库尚未迁移时启动：`cmd/api` 的 `TestRunWiresStartupThenFailsOnBusyPort` 因 `relation "admin_users" does not exist` 失败，`service` 包在并发迁移压力下 `panic: test timed out after 10m0s`（running `TestProgressionMidwayFailures`）。
- 迁移后以 `-p 1 -timeout 30m` 串行重跑：除 `cmd/api` 的 `TestRunReportsBootstrapAdminFailure` 外全部通过。该用例指向维护库 `postgres` 并假设它是空库，但该库此前已被迁移出完整 schema（含 `admin_users`），引导管理员因此成功，测试在占位端口上撞出 `bind: Only one usage of each socket address`。
- 清空维护库 `postgres` 的 `public` schema 后，`cmd/api` 单跑通过；再次 `go test ./... -p 1 -timeout 30m` 全绿（`go-test-exit=0`：21 个包 `ok`、5 个无测试文件；其中 `service` 974.2s、`httpapi` 568.5s、`store` 127.0s）。

## 5. 说明与遗留

- t909 note 的「difficulty 缺口」应予更正为「闭环已存在，缺专项测试」；其它 override 字段（base_hp、energy_cost、star_targets、terrain_config）走同一 `AdminUpdateLevel` 白名单，是否同样补齐专项测试可另立单。
- 测试环境使用专用 Docker Postgres（`lai-t913-pg`，本机回环端口），未触碰 `.local.keys`，未做任何 git 操作。
- 维护库 `postgres` 被迁移出 schema 的原因未查明（不在本单范围）；`cmd/api` 的引导管理员用例依赖它是空库，复跑前需保持其为空。
