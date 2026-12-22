# 赛季框架最小设计（只读调研，t365）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 来源：`docs/work/cross/research/2026-12-18-laiyipao-online-benchmark.md` 候选 2「赛季/活动框架（没做）」
- 性质：**只读调研 + 设计**。本文不改任何产品代码；所有结论都来自静态阅读（行号以本次工作树为准）。
- 合规边界：**不做抽奖/扭蛋**（概率类玩法），赛季只做「周期 + 任务 + 奖励 + 展示」。

## 1. 现状证据（file:line）

### 1.1 任务 / 签到 / 配置的数据模型

| 事实 | 证据 |
|---|---|
| `tasks`：`scope` 只有 daily/weekly/achievement，`enabled` 开关已存在 | `laiyipao/server/migrations/00006_economy.sql:33-42` |
| `user_tasks`：主键 `(user_id, task_id, task_date)`，`task_date DATE` 就是周期分行键 | `laiyipao/server/migrations/00006_economy.sql:44-52` |
| 签到表：`sign_in_calendar(day_index 1..7)` 与 `user_sign_ins(user_id, sign_date, day_index)` | `laiyipao/server/migrations/00006_economy.sql:19-31` |
| 游戏配置表：`game_configs(key PK, version, value JSONB)` | `laiyipao/server/migrations/00001_core.sql:43-49` |
| 迁移由 goose + `embed.FS` 跑，文件在 `migrations/` 根 | `laiyipao/server/migrations/embed.go:11`、`laiyipao/server/internal/store/store.go:219` |
| 当前最大迁移号 | `laiyipao/server/migrations/00040_admin_idempotency_created_index.sql` |

### 1.2 任务周期与业务日

| 事实 | 证据 |
|---|---|
| 合法 scope 的唯一来源 `TaskScopes = [daily, weekly, achievement]` | `laiyipao/server/internal/service/game.go:1510` |
| `periodStart(now, scope)`：achievement 终身（哨兵日），其余按**业务时区**截断自然日，weekly 取周一 | `laiyipao/server/internal/service/game.go:1534-1560`、`achievementEpoch` `:1490` |
| 业务时区常量与位置 | `laiyipao/server/internal/domain/telemetry.go:16`、`laiyipao/server/internal/service/service.go:57` |
| 业务日归一函数 | `laiyipao/server/internal/domain/telemetry.go:60` |
| 可注入时钟 `nowFunc`（测试可固定时间） | `laiyipao/server/internal/service/game.go:1522-1530` 附近 |
| 任务列表：`periodStart` 算 `day`，再按 `(user_id, task_date)` 查进度 | `laiyipao/server/internal/service/game.go:1143-1174` |
| 任务领取：先取 task 的 scope/target/reward，再 `periodStart`，再事务内查/改 `user_tasks` | `laiyipao/server/internal/service/game.go:1387-1434`（路径 `laiyipao`） |
| 进度累加 `bumpTasks`（结算时按 deltas 写 user_tasks） | `laiyipao/server/internal/service/game.go:1282` |
| 另一套周期系统（挑战次数）与任务共用业务日界，有专门测试 | `laiyipao/server/internal/service/challenge_day_boundary_test.go:38` |

### 1.3 接口与后台

| 事实 | 证据 |
|---|---|
| `GET /api/v1/config` | `laiyipao/server/internal/httpapi/routes.go:110`，handler `:794-809`（带 `if_version` → 304） |
| `/config` 响应结构 `GameConfig`（含 Levels/Enemies/…/ServerTime；版本是内容哈希） | `laiyipao/server/internal/service/service.go:1575-1621`、`:1784`、`:1789`、`:1847` |
| 任务组：`GET /tasks/`、`POST /tasks/:id/claim` | `laiyipao/server/internal/httpapi/routes.go:253-255`，handler `:1322`、`:1353` |
| 签到组：`POST /signin/`、`GET /signin/calendar`、`GET /signin/status` | `laiyipao/server/internal/httpapi/routes.go:261-266`，service `laiyipao/server/internal/service/economy.go:425`、`:463`、`:628` |
| 后台经济页接口只有 `GET /admin/economy` 与 `PUT /admin/shop/:id`（**没有任务/赛季页**） | `laiyipao/server/internal/httpapi/routes.go:413`、`:419`；前端 `laiyipao/admin/src/views/EconomyView.vue` |
| 任务种子（纯静态，无后台修改入口） | `laiyipao/server/internal/seeder/seed.go:319`，任务行 `:325-353` |

### 1.4 结论

仓库里**没有任何赛季表、赛季字段或后台开关**（`migrations/*.sql` 里 `season` 零命中）。任务系统已经是「scope + task_date 分行」的形状，赛季最自然的接入点是**再加一个 scope**，而不是另造一套。

## 2. 最小赛季设计

### 2.1 数据模型（迁移 `00041_season_framework.sql` 候选）

```sql
CREATE TABLE seasons (
    id         BIGSERIAL PRIMARY KEY,
    code       TEXT NOT NULL UNIQUE,          -- 下发给客户端的赛季代号
    name       TEXT NOT NULL,
    starts_on  DATE NOT NULL,                 -- 业务日（Asia/Shanghai）
    ends_on    DATE NOT NULL,                 -- 含当天；次日 00:00 结束
    enabled    BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (ends_on >= starts_on)
);
-- 同一时刻最多一个启用赛季
CREATE UNIQUE INDEX uq_seasons_single_enabled ON seasons (enabled) WHERE enabled;

ALTER TABLE tasks ADD COLUMN season_id BIGINT REFERENCES seasons (id);
CREATE INDEX idx_tasks_season ON tasks (season_id) WHERE season_id IS NOT NULL;
```

- 现有 `tasks` 行 `season_id IS NULL`，行为不变；赛季任务由 seeder/后台写入 `season_id`。
- `user_tasks` **不需要改**：赛季任务的 `task_date` 存该赛季的 `starts_on`，天然按赛季分行，主键与领取事务（`game.go:1410-1434`）原样复用。
- 配置开关放 `game_configs`（`00001_core.sql:44`）以外的位置更简单：用 `seasons.enabled` + 应用配置（`internal/config`）双闸，见 §2.5。

### 2.2 业务日与跨赛季日界

- 赛季窗口：`[starts_on 00:00, ends_on + 1 天 00:00)`，全部在 `Asia/Shanghai`（`domain/telemetry.go:16`、`service.go:57`）。
- `ends_on` 当天仍属该赛季；`ends_on+1` 的 00:00:00 起属下一赛季/空档。
- `periodStart` 目前是纯函数 `(time, scope)`（`game.go:1534`），无法自己知道当前赛季。设计取舍：
  - **推荐**：保留 `periodStart` 原语义，新增 `seasonWindow(now, seasons) (start, end, ok)`，在 `LoadTasks`/`ClaimTask`/`bumpTasks` 里先解析赛季，再对 `scope=="season"` 用 `season.starts_on`。
  - 不推荐把「当前赛季」塞进包级全局变量：`periodStart` 就被多处调用，隐藏状态会让边界测试不可重复（现有测试正依赖可注入 `nowFunc`）。
- `TaskScopes`（`game.go:1510`）加 `"season"` 后，`periodStart` 的 switch 必须同步（该处注释与 `TestPeriodStartHandlesEveryKnownScope` 已明确：漏 case 会红）。HTTP 层的 scope 校验测试 `internal/httpapi/task_scope_test.go:23-29` 也要加 `"season"`。

### 2.3 接口

1. **`GET /config`**（`routes.go:110`）：
   - `GameConfig`（`service.go:1575`）新增 `Season *SeasonInfo \`json:"season,omitempty"\``：`{code, name, starts_on, ends_on, enabled}`。
   - 只把**静态**字段进内容哈希（`config_version` 逻辑 `service.go:1784`）；「剩余时间」让客户端用已有的 `server_time` 算，避免每秒变版本。
2. **`GET /tasks/?scope=season`**（`routes.go:253-255`、`:1322`）：
   - 复用现有 scope 参数；启用的赛季任务照常返回 `TaskView`。
   - 赛季关闭时返回**空数组**（不是 404）：客户端无需特判，任务页自然为空。
3. **后台**（目前无任务页，`routes.go:413-419` 只有 economy/shop）：
   - `GET /admin/seasons`、`PUT /admin/seasons/:id`（启停 + 改时间），照 `PUT /admin/shop/:id` 的 `requireWritable()` 模式（`routes.go:419`）。
   - 前端在 `EconomyView.vue` 加一块「赛季」区（列表 + 启停），不新开 view 也可以。

### 2.4 与 daily/weekly、奖励、埋点的关系

- **任务**：season 是独立 scope，`user_tasks.task_date` 存赛季首日；daily/weekly 完全不受影响。
- **奖励**：仍走 `ClaimTask` 的既有事务与钱包入账（`game.go:1427-1450`），不新增发奖路径。
- **签到**：不动 `sign_in_calendar` / `user_sign_ins`（`00006_economy.sql:19-31`）；赛季可复用签到奖励而不改表。
- **埋点**：`battle_records` / telemetry 现有业务日字段不改；赛季代号建议加进事件 payload（JSONB 字段，无迁移）。

### 2.5 开关与灰度

- 双闸：应用配置开关（默认关）+ `seasons.enabled`（默认 false）。
- 灰度顺序：① 只写数据、后台可见（`/admin/seasons`）；② `/config` 下发 season 字段但任务 scope 返回空；③ 打开赛季任务。每级都能通过后台单点回滚（关 `enabled` 即可）。
- 不做「中途关赛季删进度」：关闭只影响之后的读取/领取，`user_tasks` 历史保留。

### 2.6 不做的范围

- 抽奖 / 扭蛋 / 概率奖励（合规红线）。
- 赛季排行榜、赛季皮肤商店、跨赛季归档/清档（另立任务）。
- 客户端 UI 改版（本设计只覆盖服务端契约与后台）。

## 3. 验收标准与可证伪测试清单（带库）

前置：一次性 PG 容器 + `cmd/migrate`（`laiyipao/server/cmd/migrate/main.go`）应用迁移。

1. **迁移**：`goose up` 成功；`\d seasons` 有列；`INSERT` 两条 `enabled=true` → 唯一部分索引报错；`goose down` 可回滚。
2. **日界**（表驱动 + 固定 `nowFunc`）：
   - `starts_on 00:00 - 1s` → 不属于该赛季；
   - `starts_on 00:00` / `ends_on 23:59:59` → 属于；
   - `ends_on+1 00:00` → 不属于（下一赛季/空档）。
3. **`/config`**：启用赛季时含 `season`；关闭时不含；`if_version` 命中返回 304；改了 `seasons` 行后版本哈希变化。
4. **`/tasks?scope=season`**：只返回 `season_id` 命中的任务；`task_date` = 赛季首日；`scope=season` 在无赛季时不 500（空数组）。
5. **领取**：同一任务同一赛季第二次领取 → 现有 `ErrForbidden`；赛季结束后领取 → 用新 `periodStart`，旧进度不可领。
6. **并发**：两个 goroutine 同领一条 → 只有一次成功（照 `concurrency_test.go:239 TestConcurrentClaimTaskOnlyOnce` 的模式）。
7. **后台**：无 token → 401；非 admin → 403；admin 启停 round-trip。
8. **回归**：`task_scope_test.go`、`TestPeriodStartHandlesEveryKnownScope`、签到/挑战日界测试全绿（新增 scope 后必须一并更新）。

## 4. 风险与工作量

| 项 | 风险 | 估计 |
|---|---|---|
| `periodStart` 扩 season | 调用点多（LoadTasks/ClaimTask/bumpTasks + 测试）；可能引入隐藏全局状态 | 中 · 1–2 天 |
| `/config` 版本哈希 | 动态字段（剩余秒数）误进哈希会导致客户端永远 304 不命中 | 低 · 0.5 天 |
| 后台页面 | 无现成任务页，需新增 API + UI 区块 | 低 · 0.5–1 天 |
| 测试（带库） | 日界/并发/领取回归 | 中 · 1 天 |
| 灰度与回滚 | 中途关赛季的语义要写死 | 低 |
| **合计** | | **后端 2–3 天 + 后台 0.5–1 天 + 测试 1 天** |

## 5. 未验证 / 限制

- 本次只做只读调研：没有起库、没有跑迁移、没有运行任何 Go 测试；所有行号来自静态阅读。
- 记录覆盖度数字的台账（README 的「Rust 行覆盖」）与赛季无关，未在此展开。
- `internal/service/game.go` 与 `routes.go` 都很大，行号在后续提交后可能漂移；实施时以符号名为准（`periodStart`、`LoadTasks`、`ClaimTask`、`TaskScopes`、`getConfig`）。
