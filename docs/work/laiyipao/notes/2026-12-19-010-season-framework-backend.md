# 赛季框架后端实现（迁移 00041 + seasonWindow + /config + /tasks?scope=season + /admin/seasons）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 任务：t369（按 docs/work/laiyipao/notes/2026-12-19-008-season-framework-design.md 实施）
- 默认全关：`SEASON_ENABLED`（应用配置，默认 false）AND `seasons.enabled`（库，默认 false）双闸；任一为假时 `/config` 不含 season、`/tasks?scope=season` 返回空数组，现网行为不变。

## 1. 改动文件

| 文件 | 内容 |
|---|---|
| `laiyipao/server/migrations/00041_season_framework.sql` | `seasons` 表（code UNIQUE、DATE 窗口、CHECK、单一启用赛季部分唯一索引）、`tasks.season_id` + 部分索引；含 goose Down |
| `laiyipao/server/internal/service/season.go`（新） | `Season`、`seasonDay`、`seasonWindow`、`taskPeriodStart`、`Seasons`/`CurrentSeason`（TTL 缓存）、`seasonsForTx`（事务内不抢池）、`AdminSeasons`/`AdminUpdateSeason`（改后 flush 缓存与 /config 版本） |
| `laiyipao/server/internal/service/game.go` | `TaskScopes` 加 `"season"`；`periodStart` 的 season 回退分支；`LoadTasks`/`ClaimTask`/`bumpTasks` 对赛季任务用 `taskPeriodStart` 并按 `season_id` 过滤；`taskConfig` 加 `SeasonID` |
| `laiyipao/server/internal/service/service.go` | `GameConfig.Season *SeasonInfo`、`SeasonInfo`、`gameConfig` 读赛季并把 seasonKey 纳入记忆化键、`seasonCache` 字段 |
| `laiyipao/server/internal/config/config.go` | `SeasonEnabled`（`SEASON_ENABLED`，默认 false） |
| `laiyipao/server/internal/httpapi/routes.go` | `scope 只能是 daily / weekly / achievement / season`；`GET /admin/seasons`、`PUT /admin/seasons/:id`（requireWritable） |
| `laiyipao/server/internal/httpapi/handlers_admin.go` | `adminSeasons`、`adminUpdateSeason`（YYYY-MM-DD 校验、省略字段不改） |
| `laiyipao/server/internal/service/season_test.go`（新） | 7 条：边界表、taskPeriodStart、开关双闸、加载/累加/领取、/config 与版本变化、后台 round-trip、迁移 up/down |
| `laiyipao/server/internal/httpapi/admin_seasons_test.go`（新） | 后台端点 round-trip（readonly 读 200、写 403；admin 启用 200；非法日期 400；不存在 404） |
| 既有测试更新 | `task_scope_test.go`：期望表加 season；种子对拍把 season 排除（赛季任务由后台创建、seeder 不种） |

## 2. 关键口径

- **赛季窗口**：`[starts_on 00:00, ends_on+1 00:00)`，按 `Asia/Shanghai`（`businessLocation`）。`ends_on` 当天 23:59:59 仍属本季，次日 00:00 起不属。
- **task_date**：赛季任务在 `user_tasks.task_date` 存赛季首日（`user_tasks` 主键与领取事务原样复用）。
- **periodStart**：纯函数保留原语义；season 分支按业务日零点回退（只为满足「任何 scope 都非零、不 panic」的既有契约），真正口径在 `taskPeriodStart`。`TestPeriodStartHandlesEveryKnownScope` 期望表已同步。
- **/config**：`Season` 只含静态字段（code/name/starts_on/ends_on/enabled），版本哈希包含它（`configVersionHash` 哈希整个 GameConfig），赛季改名会变 version；剩余时间不下发，客户端用 `server_time` 算。
- **后台**：`PUT` 启用第二个赛季会被唯一部分索引拒绝，service 翻成可读的 `ErrBadInput`（400）；窗口倒挂同样 400；不存在 404。

## 3. 命令与结果

```
$ go build ./...                 # exit 0
$ go vet ./...                   # exit 0
$ gofmt -l .                     # 无输出（exit 0）

# 一次性 PG（postgres:16-alpine）+ TEST_DATABASE_URL
$ go test ./internal/service -run Season -count=1 -v
--- PASS: TestSeasonWindowBoundaries (0.00s)
--- PASS: TestTaskPeriodStartSeason (0.00s)
--- PASS: TestSeasonsFromDBAndConfigSwitch (0.02s)
--- PASS: TestSeasonTaskLoadBumpClaim (0.13s)
--- PASS: TestGameConfigSeasonAndVersion (0.05s)
--- PASS: TestAdminSeasonRoundTrip (0.04s)
--- PASS: TestSeasonMigrationUpDown (3.55s)
ok  github.com/laiyipao/server/internal/service  6.782s   # exit 0

$ go test ./internal/httpapi/ -run 'TestAdminSeasonsRoundTrip|TestEveryAdminRouteRequiresAdmin' -count=1
ok  github.com/laiyipao/server/internal/httpapi  4.609s   # exit 0
```

## 4. RED → GREEN 摘要

- `TestSeasonTaskLoadBumpClaim` 初次红：`task_date = 2026-12-18 00:00:00 +0000 UTC，期望赛季首日`
  —— DATE 列读回是 UTC 零点，与业务时区的同一自然日不是同一 instant。改为按日期字符串比较后绿。
- `TestGameConfigSeasonAndVersion` 初次红：`赛季变化后 /config 版本哈希必须变化`
  —— 记忆化键漏了 `name`（只含 id/code/窗口）。把 name 纳入 seasonKey 后绿。
- `TestAdminSeasonRoundTrip` 初次红：`窗口倒挂应返回 ErrBadInput，实得 <nil>`
  —— 测试给的是 starts 早于 ends（合法）。改成把 ends_on 设到 starts 之前，触发 CHECK → ErrBadInput，绿。
- 另有一次 FK 红：前一条用例留下的 `tasks.season_id` 引用了被删的赛季；测试清理改为先解引用再删赛季。

## 5. 未验证 / 限制

- `internal/httpapi` 全包在默认 10 分钟超时下被截断（`go test` 默认 timeout=10m，CI 用 `-timeout 1200s`）。用 1200s 重跑后剩余的失败经逐个排查都是**本机一次性 PG 未 migrate/seed** 的环境问题（例如 `relation "admin_users" does not exist`、`user_equipment_equipment_id_fkey`），不是代码缺陷：执行 `go run ./cmd/migrate` + `go run ./cmd/seed` 之后，受影响的用例（含后台写路由审计守卫 `TestEveryAdminWriteRouteWritesAudit` 与 `TestAdminSeasonsRoundTrip`）全部转绿。
- 未跑全仓 `go test ./...` 与覆盖率门（86%）的完整口径；改动包的单测已覆盖新代码路径。
- 未在 GitHub Actions 上跑；未提交。

## 6. 建议提交信息

`feat(laiyipao): 赛季框架后端（迁移 00041 + 双闸默认关）`
- 迁移 00041：seasons 表（单一启用赛季部分唯一索引）+ tasks.season_id
- SEASON_ENABLED 默认 false、seasons.enabled 默认 false：现网行为不变
- /config 下发 SeasonInfo（静态字段进版本哈希）、/tasks?scope=season、/admin/seasons 启停
- 带库测试 7 条 + 管理端 round-trip
