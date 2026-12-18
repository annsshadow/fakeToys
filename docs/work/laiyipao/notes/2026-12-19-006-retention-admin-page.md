# 留存 cohort 的后台页面（接 GET /api/v1/admin/retention）

- 日期：2026-12-18（工作树取证时间）
- 任务：t360（承接 t352 的后端接口）
- 范围：`laiyipao/admin/`、`laiyipao/server/internal/apitypes/`、
  `laiyipao/server/internal/httpapi/route_consumption_test.go`、本文件

## 1. 改了什么

| 文件 | 改动 |
|---|---|
| `laiyipao/server/internal/apitypes/apitypes.go` | 注册 `RetentionCohortView`（TS 类型来源） |
| `laiyipao/admin/src/api/types.gen.ts` | `go run ./cmd/tygen` 重生成（+9 行，只多 `RetentionCohortView`） |
| `laiyipao/admin/src/api/index.ts` | 引入/导出该类型，新增 `fetchRetention({from,to})` → `GET /admin/retention` |
| `laiyipao/admin/src/views/RetentionView.vue` | 新页面：日期范围选择（默认最近 14 个业务日）、表格（首访日/用户数/D1/D7）、空态、错误条 + 重试、未就绪文案 |
| `laiyipao/admin/src/router/index.ts` | `/admin/retention` 路由（`meta.title = 留存 cohort`） |
| `laiyipao/admin/src/layouts/AdminLayout.vue` | 侧栏「运营概览」组新增入口（`TrendCharts` 图标） |
| `laiyipao/admin/tests/RetentionView.test.ts` | 新增 5 条测试 |
| `laiyipao/admin/tests/AdminLayout.test.ts` / `AdminLayout.commandPalette.test.ts` | 菜单项 10→11、图标 12→13 的契约数字同步 |
| `laiyipao/server/internal/httpapi/route_consumption_test.go` | 删除 `/admin/retention` 的 `KNOWN_UNSERVED` 豁免（前端已有调用方） |

## 2. 页面口径

- 请求参数：`from`/`to` 为业务日 `YYYY-MM-DD`（右端含当天），默认 `[今天-13, 今天]`
  （今天按 `Asia/Shanghai` 算，`Intl.DateTimeFormat('en-CA', { timeZone })`）。
- 表格列：首访日 / 用户数 / D1 / D7。
- **未就绪**：`d1Ready=false` 或 `d7Ready=false` 时显示「未就绪」，不显示 0
  （服务端对还没发生的 Dn 给 0 + Ready=false，直接显示 0 会被误读成「全部流失」）。
- 空态：说明「该时间窗内没有任何埋点事件」并给重载按钮。
- 错误态：`LoadErrorAlert` 常驻可重试 + toast；失败时保留旧数据。
- 只读页面：没有任何写守卫（readonly 账号也可看）。

## 3. 验证

前端：

```
$ cd laiyipao/admin && pnpm type-check        # vue-tsc --noEmit → exit 0
$ cd laiyipao/admin && pnpm type-check:test   # tsc -p tsconfig.vitest.json → exit 0
$ cd laiyipao/admin && pnpm vitest run tests/RetentionView.test.ts
 ✓ tests/RetentionView.test.ts (5 tests) 429ms      Test Files 1 passed | Tests 5 passed
$ cd laiyipao/admin && pnpm test
 Test Files  1 failed | 89 passed (90)
      Tests  2 failed | 1022 passed (1024)
```

全量里仅剩的 2 条失败是**环境问题、与本改动无关**：
`tests/WikiEnemyMechanics.test.ts` 的两条用例要执行
`bash docs/work/laiyipao/audits/round33-wiki-enemy-mechanics/zero-secret-scan.sh`，
本机没有可用 bash：
`WSL ... execvpe(/bin/bash) failed: No such file or directory` /
`Error: Command failed: bash -n ...`。在 Linux/CI 上可跑。

后端：

```
$ cd laiyipao/server && go build ./...                                  # exit 0
$ cd laiyipao/server && gofmt -l internal/ cmd/                         # 无输出
$ cd laiyipao/server && go run ./cmd/tygen -check
tygen: D:\WORKSPACE\fakeToys\laiyipao\admin\src\api\types.gen.ts is up to date   # exit 0
$ cd laiyipao/server && go test ./internal/httpapi/ -run 'TestEveryRouteHasClientCaller|TestEveryExemptionIsJustified|TestRouteScannerStillFindsRoutes' -count=1 -v
--- PASS: TestEveryRouteHasClientCaller (0.05s)
--- PASS: TestEveryExemptionIsJustified (0.00s)
--- PASS: TestRouteScannerStillFindsRoutes (0.00s)
ok  github.com/laiyipao/server/internal/httpapi  0.098s
```

## 4. 未做 / 已知限制

- 未跑 admin 的 `size:check`（新页面会让包变大；本任务未要求，也没改构建配置）。
- 未在真实后端上点一遍页面（本机没起后端）；请求参数与渲染由单测钉住。
- Wiki 的两条 bash 用例需要在有 bash 的环境跑。
