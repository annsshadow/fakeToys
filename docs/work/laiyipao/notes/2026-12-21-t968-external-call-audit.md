# t967 laiyipao 外部调用审计（http.Client 超时 / ctx 传递 / body 关闭）

- 任务：t967（2026-12-21）
- 范围：`laiyipao/server` 内所有 http.Client / http.Get/Post、exec.Command、DNS/第三方 API、内部 RPC 调用
- 结论：**生产请求路径 0 个候选**。唯一的第三方 HTTP 调用（微信 code2session）已满足 ctx 传递、
  超时、body 关闭、错误处理四项；补充了一条「父 ctx 取消必须立刻中止」的回归测试并做了注入反证。
- 改动仅测试：`laiyipao/server/internal/service/coverage_final_test.go`。

## 1. 取证与判定表

检索口径：`http.Client{`、`http.Get/Post`、`http.DefaultClient`、`http.NewRequest`、`.Do(`、
`exec.Command`、`net.Dial`、`RoundTripper`、`http.Transport`；另查生产代码里的
`context.Background()/TODO()` 与 `go func(`。

| # | 位点 | 类型 | Timeout | ctx 传递 | Body 关闭 | 错误处理 | 判定 |
|---|---|---|---|---|---|---|---|
| 1 | `internal/service/economy.go:27-70` `code2Session` | 第三方 HTTP（微信 jscode2session） | 有：每请求 `context.WithTimeout(ctx, 8s)`（:39-40） | 有：`http.NewRequestWithContext(ctx,...)` + `req.WithContext(reqCtx)`（:34、:42） | 有：`defer resp.Body.Close()`（:46） | 有：构造/调用/读取/解析/errcode/openid 全部包装返回 | **非候选**；补取消路径回归测试（见 §3） |
| 2 | `cmd/smoke_restore/main.go:126、219-234` | 运维 CLI HTTP | 有：`http.Client{Timeout: 30s}` | 有：`NewRequestWithContext(s.ctx,...)` | 有：`defer resp.Body.Close()` | 有：全部返回 err | 非候选（非请求路径） |
| 3 | `cmd/loadtest/main.go:49-58、100-124` | 压测 CLI | 有：`Timeout: 60s` | 有：warmup ctx + 主循环 `ctx.Err()` | 有：`io.Copy(io.Discard)` + `Close` | 计数并继续（压测语义） | 非候选（非请求路径） |
| 4 | `cmd/playertest/main.go:168-190、202-211` | 场景 CLI | 有：`Timeout: 60s` | 无（CLI 顺序调用，不接请求 ctx） | 有：`defer resp.Body.Close()` | 返回状态码 | 非候选：非请求路径且 60s Timeout 兜底（备注：若将来并发化可接 ctx） |
| 5 | `exec.Command` | 子进程 | — | — | — | — | 只存在于测试：`cmd/seed/main_coverage_test.go:81/95`、`internal/domain/secrets_leak_test.go:115`；生产代码 0 处 |
| 6 | DNS / 内部 RPC | — | — | — | — | — | 无：单体，无 gRPC/RPC 客户端；DNS 只由 HTTP 栈完成 |
| 7 | `http.Server`（`cmd/api/main.go:244-245`） | 入站 | `ReadTimeout 15s`、`WriteTimeout 20s`；停机 `ShutdownWithTimeout(grace)` | 入站 ctx 来自请求 | — | 有 | 非候选（入站侧） |
| 8 | 生产 goroutine：`httpapi/routes.go:574-582`、`service/game.go:650-659`、`service/service.go:1444-1447`、`service/stats.go:397-400`、`service/adminuserdetail.go:197-205` | 内部并发 | 无（跟随请求） | **全部把调用方 ctx 传进 service 调用**（不新造 Background） | 不适用 | 结果经 `wg.Wait()` 收集后统一返回 | 非候选 |

- 生产代码里 `context.Background()` 仅出现在 `internal/testutil/scratchdb`（测试工具）；
  `service.go:977-991` 的注释还专门记录了「曾用 Background 丢弃调用方 ctx」并已修复。
- 重试：外部调用没有重试环；loadtest 的循环是压测本身，不是无退避重试。

## 2. 判据应用

- 请求路径上没有 ctx 传递 → 未发现（code2Session 传递；goroutine 全部传调用方 ctx）。
- http.Client 无 Timeout → 生产调用有 per-request 8s 超时；CLI 均显式 Timeout。
  `http.DefaultClient` 本身无 Timeout，但本调用用请求级 ctx 覆盖，等价于超时，故非候选。
- resp.Body 未 Close → 未发现（每个成功响应都 defer Close；loadtest 还先 drain）。
- 重试无退避 → 无重试。

## 3. 补充的回归测试与注入反证

- 现有测试只覆盖构造失败（非法 URL）、读取失败（连接掐断）与连接拒绝；**缺父 ctx 取消路径**。
- 新增 `internal/service/coverage_final_test.go` `TestCode2SessionHonorsContextCancel`：
  httptest 服务端挂起不响应，100ms 后取消父 ctx；断言
  `errors.Is(err, context.Canceled)` 且耗时 < 5s（不能用 8s 自带超时兜底蒙混过关）。
- 基线（未注入）：PASS，0.11s。
- 注入：`economy.go:39` 的 `context.WithTimeout(ctx, 8*time.Second)` 改成
  `context.WithTimeout(context.Background(), 8*time.Second)`（丢弃父 ctx）。
- 实测：`--- FAIL: TestCode2SessionHonorsContextCancel (8.01s)`，`FAIL`（父 ctx 被丢弃后只能等 8s）。
- 还原：`internal/service/economy.go` SHA256 回到基线
  `53E985A6107BED294B758BAB020DEDAF91B47C1B4DB9A6FF09BCCF60AEFBDAA6`，复跑 PASS。

## 4. 门禁

| 门禁 | 命令 | 结果 |
|---|---|---|
| gofmt | `gofmt -l internal/service/economy.go internal/service/coverage_final_test.go` | 无输出 |
| go vet | `go vet ./...` | 0 |
| 定向测试 | `go test ./internal/service -run TestCode2Session -v` | 3/3 PASS（新增用例 0.11s） |
| 全量测试 | `go test ./... -p 1 -timeout 30m`（PG 容器 `lai-t913-pg`，`TEST_DATABASE_URL=postgres://postgres@127.0.0.1:<port>/laiyipao?sslmode=disable`） | EXIT=0；httpapi 582.399s、service 1024.911s、domain 12.886s，其余包 ok/cached |
| docs-integrity | `node scripts/check-docs-integrity.mjs`（仓库根） | EXIT=0：58 份 solutions、失效 0、tracked 7737、.tmp 0 |

## 5. 改动

- `laiyipao/server/internal/service/coverage_final_test.go`：新增取消路径回归测试。
- `docs/work/laiyipao/notes/2026-12-21-t968-external-call-audit.md`（本文件）。
- 业务代码 0 改动（审计后无候选）。
