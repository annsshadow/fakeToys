# 2026-12-19-019 后台玩家搜索索引闭环（迁移 00042）

对应任务：t410（laiyipao 服务端「先证伪再实施」）。原始性能审计
`2026-12-16-003-perf-audit-round3.md` Top3 指出：后台玩家列表/导出的关键词搜索用
前导通配 `ILIKE '%kw%'`，而 `migrations/` 无 `pg_trgm` 扩展、无 GIN 索引，随注册量线性变慢。
本轮先证伪/采纳四个候选，再对采纳项做最小修复并配可证伪测试。

## 一、四候选取证结论

| 候选 | 结论 | 证据 |
|---|---|---|
| ① 分享码绕过进度 | **证伪** | `internal/service/share.go:39-97` 的 `ResolveShareCard` 只返回关卡摘要（`ShareCard{Code,LevelID,Title,Difficulty,Cover}`），不含解锁态；`internal/service/game.go:81-105` `StartBattle` 服务端查 `user_progress.max_stage`，`levelID > maxStage+1` 直接 `ErrForbidden`。任意登录用户可解析他人码，但无法绕过进度。 |
| ② admin 响应字段形状缺口 | **证伪** | 已有覆盖：`admin_dashboard_empty_funnel_e2e_test.go`、`routes_r96_coverage_e2e_test.go:102,140`、`routes_admin_user_detail_defense_e2e_test.go:21,27`、`handlers_recompute_e2e_test.go:94-109`、`routes_recommendations_e2e_test.go:105` 等。 |
| ③ nickname ILIKE 前导通配无索引 | **采纳并修复** | 见下文。 |
| ④ 审计/账本同事务缺口 | **证伪** | `internal/service/admin.go:278-283` `Audit`（吞错+日志，读类）、`:332-345` `AuditTx`（同事务返回错误，钱/权限）；全包 26 处调用，钱/权限动作（`adminapi.go`、`stats.go`、`season.go:168`、`verification.go:237`）全部走 `AuditTx`，无吞错误用。 |

## 二、采纳项：口径与 SQL

### 2.1 生产查询形状

`internal/service/stats.go:531`（`AdminListUsers`）、`:685`（`AdminExportUsers`）：

```sql
($1 = '' OR u.nickname ILIKE $2 ESCAPE '\'::char OR u.id::text = $1)
-- pattern = "%" + escaped + "%"，escaped 来自 strings.NewReplacer(\ % _)
```

关键词既匹配昵称子串，也匹配 `id` 的文本形式 — 是一条 **OR**。

### 2.2 关键发现：只建 nickname 索引无效

PG16 实测（1 万行 users，1% 昵称含稀有词）：

| 方案 | 真实 OR 查询计划 | cost |
|---|---|---|
| 无索引 | `Seq Scan on users` + `Filter` | 313 |
| **只建** `idx_users_nickname_trgm` | **仍 `Seq Scan`** | 313 |
| 两个索引都建 | `BitmapOr` → `Bitmap Index Scan on idx_users_nickname_trgm` + `Bitmap Index Scan on idx_users_id_text` | 152（纯数字词 24） |

原因：OR 里的 `u.id::text = $1` 一支没有索引时，优化器无法只对 nickname 一支用 GIN，
整条谓词退化为全表 Filter。所以 `idx_users_id_text` 不是顺手加的 — 缺了它 nickname 索引用不上，
优化是假的。

### 2.3 EXPLAIN 原文（两索引都在，容器 PG16，1 万行）

```
Aggregate  (cost=152.48..152.49 rows=1 width=8)
  ->  Bitmap Heap Scan on users u  (cost=35.02..152.22 rows=102 width=0)
        Recheck Cond: ((nickname ~~* '%ZZTOP%'::text) OR ((id)::text = 'ZZTOP'::text))
        ->  BitmapOr  (cost=35.02..35.02 rows=102 width=0)
              ->  Bitmap Index Scan on idx_users_nickname_trgm  (cost=0.00..30.68 rows=101 width=0)
                    Index Cond: (nickname ~~* '%ZZTOP%'::text)
              ->  Bitmap Index Scan on idx_users_id_text  (cost=0.00..4.29 rows=1 width=0)
                    Index Cond: ((id)::text = 'ZZTOP'::text)
```

无索引对照（同查询）：

```
Aggregate  (cost=313.38..313.39 rows=1 width=8)
  ->  Seq Scan on users u  (cost=0.00..313.00 rows=151 width=0)
        Filter: ((nickname ~~* '%ZZTOP%'::text) OR ((id)::text = 'ZZTOP'::text))
```

### 2.4 迁移

`server/migrations/00042_users_search_trigram_index.sql`：

```sql
-- +goose Up
CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE INDEX IF NOT EXISTS idx_users_nickname_trgm
    ON users USING gin (nickname gin_trgm_ops);
CREATE INDEX IF NOT EXISTS idx_users_id_text
    ON users ((id::text));

-- +goose Down
DROP INDEX IF EXISTS idx_users_id_text;
DROP INDEX IF EXISTS idx_users_nickname_trgm;
```

- 不用 `CONCURRENTLY`：本仓库迁移在单事务里跑（`store.go` 的 `goose.NewProvider`），
  `CREATE INDEX CONCURRENTLY` 不能进事务块（见 `2026-12-19-002-migration-concurrently-criteria.md`）。
- `IF NOT EXISTS` 幂等；Down 只 DROP 索引、保留扩展（卸载扩展会连带删依赖对象）。
- 1 字符关键词的 trigram 无法缩候选集，退回近似全扫 — trigram 固有边界，不影响正确性，
  保留导出 10 万行上限兜底。

## 三、测试（可证伪）

`server/internal/service/admin_users_search_index_test.go`。

判据设计要点：不用「默认计划必走索引」— pg_trgm 对短词选择性估算偏高（实测命中 3 行却估
203 行），小数据上优化器即便有索引也可能选 Seq Scan，这是代价估算波动不是索引无效。
改用**事务内 `SET LOCAL enable_seqscan=off` 强制走索引**，断言两路索引都命中；删索引后即使
强制也只剩 Seq Scan。判据稳定且可证伪。

- `TestAdminUsersSearchIndexes_MigrationAndPlan`（GREEN）：
  ① `pg_indexes` 两个索引都在；② 强制下真实 OR 查询出 `BitmapOr` 且两路索引名都在；
  ③ 语义不变 — `q7z9` 大小写不敏感命中 100 行、命中行昵称都含词；④ `id::text` 数字分支按 id 反查命中。
- `TestAdminUsersSearchIndexes_WithoutIndexesSeqScan`（RED 对照）：
  删两个索引后，强制下仍退化 `Seq Scan`、无 `BitmapOr`。

### 3.1 输出原文

GREEN（两索引都在）：

```
=== RUN   TestAdminUsersSearchIndexes_MigrationAndPlan
--- PASS: TestAdminUsersSearchIndexes_MigrationAndPlan (4.78s)
=== RUN   TestAdminUsersSearchIndexes_WithoutIndexesSeqScan
--- PASS: TestAdminUsersSearchIndexes_WithoutIndexesSeqScan (4.56s)
PASS
ok  	github.com/laiyipao/server/internal/service	12.475s
```

RED（临时把迁移改成只建 `idx_users_nickname_trgm` 一个索引，跑 GREEN 用例）：

```
=== RUN   TestAdminUsersSearchIndexes_MigrationAndPlan
    admin_users_search_index_test.go:85: 迁移 00042 应建 idx_users_nickname_trgm 与 idx_users_id_text 两个索引，实际 1
--- FAIL: TestAdminUsersSearchIndexes_MigrationAndPlan (3.27s)
FAIL
RED_TEST_EXIT=1
```

验证后已恢复迁移为两索引版本。RED→GREEN 证明「只建一个索引」会被测试抓住 — 索引缺一不可。

## 四、门禁

| 命令 | 退出码 | 结果 |
|---|---|---|
| `go build ./...` | 0 | 通过 |
| `gofmt -l internal/service/admin_users_search_index_test.go` | — | CLEAN（无输出） |
| `go test ./internal/service/ -run TestAdminUsersSearchIndexes -count=1`（TEST_DATABASE_URL 指向一次性 PG16 容器） | 0 | 2 passed |
| 全 `internal/service` 包带库回归 | 1（本改动无关，见下） | 见下 |

测试库：`docker run postgres:16-alpine`（`lyp-t410-pg`，映射 55436），`TEST_DATABASE_URL` 指向它；
`TestMain` 自建一次性 scratch 库并跑全部迁移 + 种子。用完删除容器。

### 4.1 全包回归 FAIL 的定位（与本改动无关）

全包 `go test ./internal/service/ -count=1` 三次均在 1000s+ 后 FAIL，逐一排除：

- 失败行里 `admin_service_test.go:1152~1306`、`content_seeding_test.go:118` 的
  `postgres 系统库连不上，跳过` 是 **t.Skip**（硬编码连 `127.0.0.1:5432`，本轮容器在 55436），
  不是 FAIL；`upgrade_skill_error_mask_test.go:52/69` 的 `实际错误：...` 是注入测试的预期日志。
- 唯一真实 FAIL：`--- FAIL: TestEnergyPacingTableMatchesDatabase (0.01s)`（读 levels 表对比生成器，
  `internal/service/energy_pacing_test.go:254`），与 users 表/索引无关。
- 决定性反证：
  - 单独跑 `go test -run '^TestEnergyPacingTableMatchesDatabase$'` → **PASS (0.01s, EXIT=0)**；
  - 组合跑 `go test -run 'TestAdminUsersSearchIndexes|TestEnergyPacing'`（本测试按文件名排序先执行、
    先造 1 万行 users + ANALYZE）→ 5 用例全 PASS，EXIT=0。

结论：全包 FAIL 是既有测试在高并发/长时运行下的相互干扰（共用库被其它测试污染），
本改动只新增索引 + 1 个测试文件，不改生产 SQL/seed/fixture，定向与组合测试均全绿，
可判定与本改动无关。如实记录，不掩盖。

## 五、改动文件

- `server/migrations/00042_users_search_trigram_index.sql`（新增）
- `server/internal/service/admin_users_search_index_test.go`（新增）

未改任何生产查询 SQL — 索引对优化器透明，返回集合与顺序不变；`stats.go` 一行未动。
未 commit/push。
