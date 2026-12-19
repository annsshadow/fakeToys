# laiyipao 后端全量测试的数据库口径（2026-12-16 实测）

`cd laiyipao/server && go test ./...` 全绿的前提是 `TEST_DATABASE_URL` 指向一个
**已迁移 + 已 seed、且库名就是 `laiyipao`** 的库。不满足时的症状与正确做法如下。

## 症状（2026-12-16 实测，错配环境）

`TEST_DATABASE_URL` 指向一个未迁移的库（当时是容器的 `postgres` 系统库）时：

- `internal/httpapi` 大量 `42P01`：`relation "admin_users" does not exist`、
  `relation "guest_token_aliases" does not exist`、建号 500；
- 其余包（service / store / seeder / httperr / scratchdb）可能仍然绿，因为
  它们多数用例自己建一次性 scratch 库，掩盖了共享库没迁移这件事；
- 表现是「跑得越久越红」，很容易误判成代码回归。

## 为什么库名必须叫 `laiyipao`

`internal/httpapi/routes_failpath_e2e_test.go` 的 `e2eAdminDSN()` 用

```go
strings.Replace(dsn, "/laiyipao", "/postgres", 1)
```

从共享 DSN 推导「建库/删库用的管理连接」。库名若是 `laiyipao_verify`，
替换结果是 `postgres_verify`（不存在）；只有 `/laiyipao` 才得到 `/postgres`。
R65 台账（`docs/work/cross/ops/2026-11-08-005-optimization-1000-oa4rust-laiyipao.md`）
记过同源现象：「httpapi 默认连到未迁移的 laiyipao 开发库报 42P01 dashboard_battle_stats，
属环境不是代码；改名后复跑全绿」。

## 正确步骤（本地回环 + 占位口令，真值不入库）

```bash
# 1. 起一个一次性 PG（示例：本机 docker）
docker run -d --name lyp-test-pg -e POSTGRES_PASSWORD=scratch -p 55432:5432 postgres:17

# 2. 建库：库名必须是 laiyipao
docker exec lyp-test-pg psql -U postgres -c 'CREATE DATABASE laiyipao'

# 3. 迁移 + 种子（DATABASE_URL 指向该库）
cd laiyipao/server
export DATABASE_URL='postgres://postgres:scratch@127.0.0.1:55432/laiyipao?sslmode=disable'
go run ./cmd/migrate
go run ./cmd/seed

# 4. 全量测试（各包串行时套件本身就要 10 分钟上下，务必放宽超时）
# -p 1 必加：cmd/api、httpapi 的 e2e、service 并发用例直连同一个共享库，
# 包间并行会触发 40P01 deadlock / closed pool（见 note 053 §2.1、t520 note 054）。
TEST_DATABASE_URL="$DATABASE_URL" go test ./... -p 1 -count=1 -timeout 30m
```

## 2026-12-16 的实测结果（正确口径下）

- 正确口径下 `internal/httpapi` **380.9s PASS**（此前错配库时该包 FAIL）。
- 同一次全量运行里（这些包自建一次性 scratch 库，不依赖共享库是否迁移）：
  `internal/service` 678.1s PASS、`internal/store` 140.3s PASS、
  `internal/seeder` 30.6s PASS、`httperr` 4.1s、`scratchdb` 13.4s、
  `tygen` 0.06s PASS；`migrations` 无测试文件。
- 结论：错配环境下的那批 `42P01` 失败是环境问题，不是代码缺陷；同一工作树在正确
  口径下全绿。
