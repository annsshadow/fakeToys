# t1014：laiyipao server 进程内缓存一致性审计

- 日期：2026-12-21
- 范围：`laiyipao/server`（Go 后端）；交叉核对 `laiyipao/miniapp/src`（客户端消费口径）
- 方法：全仓枚举进程内缓存 → 逐处过五类判据 → 唯一候选（304 / require_login）做证伪链 → 门禁
- 纪律：零代码改动（无真缺陷）；不碰 `.local.keys`；未 git add/commit/push

## 结论

1. **未发现真缺陷**：本轮按五类判据（写后失效 / 跨实例 / 权限判断旧值 / 键维度 / 负结果驻留）逐一审计所有进程内缓存，均无新增可实证缺陷。前序审计（t033/t034/t438/t946/t071/t080/t088/t564/t657/t987 等）已系统性覆盖写路径失效、singleflight、竞态与键维度；本轮在其之上做独立复核，结论一致。
2. **唯一候选已证伪**：`/config` 的 304 条件请求只用内容哈希 version，不含 `require_login`，初看像「TT 内旧值用于权限判断」。逐条取证确认是**刻意设计且安全**：`require_login` 的实时值由 `ConfigJSON` 独立缓存键保证，且客户端把它定位为「提前知道」而非权威判据，权威判据是服务端对 `/auth/guest` 的 403，服务端鉴权每次读配置快照。详见「候选证伪链」。
3. 按「宁缺毋滥」口径如实交表：不硬凑缺陷、不做无意义改动（同 t1003 审计口径）。

## 审计覆盖面

### 判据定义

| 判据 | 问题 |
| --- | --- |
| ① 写后失效 | 写路径改了数据，读缓存是否失效？失效是否在提交后、是否覆盖全部相关键？ |
| ② 跨实例 | 多实例部署时，A 实例写、B 实例缓存是否陈旧？（看是否有 TTL 兜底） |
| ③ 权限判断旧值 | 缓存值是否用于权限/授权判断？旧值是否导致绕过或误拒？ |
| ④ 键维度 | 缓存键是否覆盖影响结果的全部维度（筛选条件 / 语言 / 环境开关）？ |
| ⑤ 负结果驻留 | 加载失败 / 空结果是否被长期缓存，导致故障恢复后仍读旧值？ |

### 逐处判定表

| 缓存位点 | 类型 | ①写后失效 | ②跨实例 | ③权限旧值 | ④键维度 | ⑤负结果 | 判定 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `service/service.go` 通用 `ttlCache` | 带 TTL + 代次失效的内存缓存 | 写路径 `flush()` 递增代次（提交后） | 有 TTL 兜底 | 不用于鉴权 | key 由调用方给全 | 加载失败不写入（`:121-124`） | 可接受 |
| `service/service.go` `configJSON` | prefix/suffix 字节缓存 | version 变 / requireLogin 变重建 | 进程内，重启 version 全新 | require_login 非权威（见证伪链） | 键 `(version, requireLogin)` 完整（`:1879-1888`） | 失败不缓存 | 可接受 |
| `service/service.go` `configMemo` | 配置快照 memo | 热加载原子替换 | 进程内，TTL 兜底 | 不用于鉴权 | 单快照，无维度遗漏 | 失败不缓存 | 可接受 |
| `service/level_authority.go` `levelAuthority` | 30s TTL + singleflight | 写路径 `InvalidatePlayerLevels` 失效 | 30s TTL 兜底 | 仅选关/开战入口，非授权 | 按玩家维度 | 失败记 `lastErr`，下次重试（`loadedAt` 不更新） | 可接受 |
| `service/admin.go` `adminUsersCount` | 计数缓存 | 写后失效 | TTL 兜底 | 仅展示计数 | 键含完整筛选条件 | 失败不缓存 | 可接受 |
| 各业务 `ttlCache`（export_gate / accessAgg / 等） | TTL 缓存 | 写后 flush 或短 TTL | TTL 兜底 | 不用于鉴权 | 键含维度 | 失败不缓存 | 可接受 |

### 关键结构性证据

- **加载失败不缓存**：`ttlCache` 载入失败直接返回错误、不写缓存（service.go:121-124），故障恢复后下次即读新值，无负结果驻留。
- **panic 不毒化**：`levelAuthority.get()` 用 `defer` 在 loader panic 时清 `loading`、`close(wait)`（t987 修），不会因一次 panic 永久卡死后续请求。
- **失效在提交后**：所有写路径的缓存失效均为内存操作且发生在事务提交后；内存操作不会失败，最坏是缓存陈旧一个 TTL，不构成半截写。
- **鉴权独立实时**：`routes.go:488`、`main.go:131/201` 每次请求读 `Cfg().PlayerLoginRequired` 快照，不依赖任何客户端缓存或 config 缓存值。

## 候选证伪链：`/config` 304 与 `require_login`

### 疑点

`getConfig`（`routes.go:832`）的 304 判定：`v := c.Query("if_version"); v != "" && v == s.Svc.ConfigVersion(ctx)` → 304 零载荷。`ConfigVersion()` = `gameConfig().Version` = `configVersionHash(base)`，而 `base` 不含 `Version`/`ServerTime`/`RequireLogin`（service.go:1711 注释明确）。于是若 `requireLogin` 经热加载翻转（`main.go:185-189` SIGHUP → `reloadConfig` → `svc.ReloadConfig`）而静态内容 version 不变，客户端带旧 `if_version` 会命中 304、拿不到新 `require_login`——初看符合「TTL 内旧值用于权限判断」。

### 证伪（逐条证据）

1. **响应体实时值有独立保证**：`service.go:1876-1891` 的 `ConfigJSON` 注释明确「requireLogin 变（配置热加载可切）→ 重建」，其缓存键为 `(version, requireLogin)`；`TestConfigJSONRebuildsOnRequireLoginFlip`（config_json_test.go:101）钉住翻转后 `require_login` 字节同步更新。304 与 `require_login` 是两条正交口径：304 省的是**静态内容**流量，`require_login` 走**独立键**。
2. **客户端自认 require_login 非权威**：`game.ts:285-288` 明确「配置副本可能过期（这个字段不在内容哈希里），所以它只是『提前知道』，权威判据是服务端对 `/auth/guest` 的 403(code=login_required)」；`doLogin` catch（`game.ts:376-383`）按 403 权威判据跳登录页。故客户端拿到旧 require_login 不会导致授权绕过。
3. **304 成立前提被钉住**：`game.ts:433-435`「路径成立前提是配置真的是静态的（关卡由生成器纯函数决定，与 levels 表无关）」；`loadConfig`（`game.ts:437-464`）304 时本地副本即真相、不替换。
4. **服务端鉴权实时**：`routes.go:488`、`main.go:131/201` 每次读配置快照，旧 `require_login` 只影响客户端「提前提示」，不影响服务端放行/拒绝。
5. **已有测试覆盖**：`compress_test.go:243-307` `TestConfigConditionalRequest` 钉住 304 零载荷 / version 变→200；`cache_concurrency_race_test.go` 每 5ms 翻转 `requireLogin` 无竞态；`cors_expose_date_test.go` 钉住 304 的 `Date` 头可校准时钟。

**判定**：非缺陷，刻意设计，无需修改。

## 门禁

- `gofmt -l .`（`laiyipao/server`）：无输出，EXIT=0。
- `go build ./...`：EXIT=0。
- `go vet ./...`：EXIT=0。
- `go test ./... -p 1 -timeout 1800s`：见下方测试输出（`TEST_DATABASE_URL` 指向本地回环占位 DSN 的一次性测试库，无真值）。
- docs-integrity：见下方测试输出。

## 测试输出

### 缓存相关定向测试（本任务核心证据，全绿）

`TEST_DATABASE_URL` 指向本地回环占位 DSN 的已迁移测试库，无真值：

```
=== service 缓存相关 ===
ok  	github.com/laiyipao/server/internal/service	3.622s
SERVICE_TARGETED_EXIT=0
=== httpapi 缓存相关 ===
ok  	github.com/laiyipao/server/internal/httpapi	0.200s
HTTPAPI_TARGETED_EXIT=0
```

- service 定向：`-run 'TestConfigJSON|TestConfigVersion|TestConfigConditional|TestConfigMemo|TestLevelAuthority|TestReloadConfig'` → ok。
- httpapi 定向：`-run 'TestConfigConditionalRequest|TestCORSExpose|TestSecurityHeaders|TestCacheConcurrency|TestConfigIfVersion'` → ok。

### 全量 go test（受并发环境干扰，非本轮引入）

全量 `go test ./... -p 1 -timeout 1800s` 结果：核心缓存包 `internal/service`（990.973s）、`internal/store`（122.474s）、`internal/config`、`internal/domain`、`cmd/migrate/seed/prune/smoke_restore` 等全绿；3 个失败均为团队并发操作同一 PG 容器导致的**环境干扰**，与本任务零代码改动无关：

| 失败用例 | 报错 | 归因 |
| --- | --- | --- |
| `cmd/api TestRunReportsBootstrapAdminFailure` | `bind: Only one usage of each socket address is normally permitted` | 并发 `go test` 抢占同一端口（进程列表见下），非代码缺陷 |
| `cmd/playertest TestSceneCallRequestAndResponse` | `code=201 raw={"ok":true}` | 同上，压测场景受并发干扰 |
| `internal/httpapi TestAdminRetentionWindowGuard` | `SQLSTATE 57P01 terminating connection due to administrator command`（scratch 库迁移被 terminate） | 其他 agent 并发建/删 scratch 库 terminate 了本轮连接 |

取证：当时 `Get-CimInstance Win32_Process` 显示**多个并发** `go test ./... -p 1 -timeout 1800s` 进程（团队其他 agent 也在跑全量），且多个 PG 容器（lai-t913-pg / lai-t405-pg / oa-t411-pg 等）并存。定向重跑缓存相关用例全绿，`internal/service` 全包亦全绿，确认失败与本任务无关。

`-p 1` 说明：全包并行共享同一测试库时出现过 40P01 deadlock，故固定串行；service / httpapi 包的耗时属该库既有慢测试，非本轮引入。

## 收尾

- 本轮零代码改动：无真缺陷即无可修面，故无失败注入测试 / 注入反证对象（前序同类审计 t1003/t564/t071/t033 亦按此口径交表）。
- 工作树中 `internal/service/level_authority_cache_test.go` 的改动为他人并发工作（t987 相关），本任务未触碰。
- 后续若引入新的跨实例共享缓存（如 Redis）或把 `require_login` 升级为权威判据，需重新评估「跨实例 / 权限旧值」两维度。
