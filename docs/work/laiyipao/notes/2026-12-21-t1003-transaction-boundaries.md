# t1003：laiyipao server 写路径事务边界与部分失败审计

- 日期：2026-12-21
- 范围：`laiyipao/server`（Go 后端）为主；未发现需波及 oa4rust 的跨介质写缺口
- 方法：全仓 grep 事务起点（`.Begin` / `.BeginTx`）→ 逐函数人工读源码判定 → 独立静态初筛脚本（按函数边界找「写语句≥2 且无事务迹象」）复核 → 门禁
- 纪律：零代码改动（无真缺陷）；不碰 `.local.keys`；未 git add/commit/push

## 结论

1. **未发现真缺口**：本轮审计的三类判据（半截写入 / 吞错提交 / 无补偿）在 laiyipao/server 生产写路径上均无新增可实证缺陷。前序审计（t033/t438/t946/t564/t071/t080/t088/t657）已系统性覆盖写端点事务化、吞错、并发锁序与幂等；本轮在其之上做独立复核，结论一致。
2. **静态初筛仅 2 候选，逐条读源码后均判定为误报**（见「误报理由」），无「写语句≥2 且真不在事务」的函数。
3. **结构性检查**：生产代码的事务 `Commit` 全部检查错误；所有 `defer tx.Rollback` 符合 Go 惯例（提交后为空操作、失败时已有主错误）；缓存失效均为内存操作且发生在提交后；生产代码无消息/文件写入的外部副作用（CSV 导出是 HTTP 响应流，非跨介质持久化）。
4. 按「宁缺毋滥」口径如实交表：不硬凑缺陷、不做无意义改动。

## 取证方法与覆盖面

### 事务起点清单（生产代码）

| 文件:行 | 类型 | 说明 |
| --- | --- | --- |
| `store/pool_wrap.go:277` `Pool.Begin` / `:286` `BeginTx` | 事务包装 | Acquire→Begin；R90 边界：Acquire 超时发生在事务开始前，无「事务已开但等第二条连接」半状态；R83 AST 守卫保证「事务内再取池」0 违规。 |
| `service/adminuserdetail.go:123` `BeginTx(RepeatableRead, ReadOnly)` | 只读事务 | t034 已修：用户行与验真统计同快照，`:170` Commit 检查错误。 |
| `service/mail.go:165` `Begin` → `:207` `Commit` | 写事务 | `ClaimMail` 原子领取，错误传播；Commit 检查错误。 |
| `service/player_account.go:306` `Begin` → `:336` `Commit` | 写事务 | 用户升级/账号写，Commit 检查错误。 |
| `service/stats.go:354` `Begin` + `defer Rollback` | 写事务 | 统计写，标准 defer 收尾。 |
| `service/telemetry.go:85` `Begin` → `:154` `Commit` | 写事务 | `IngestEvents` 单事务 + CTE，错误全检查。 |
| `seeder/seed.go:43` `Begin` → `:80` `Commit` | 写事务 | 启动种子写入，Commit 检查错误。 |

### 逐处判定表

判据：① 两步写之间失败 → 已写半截（应回滚）；② 事务内吞错继续提交；③ 先写库后写外部无补偿/outbox；④ defer Rollback 缺失或 Commit 错误被忽略；⑤ 幂等键缺失导致重试双写。

| 位点 | 事务归属 | 判定 | 理由 |
| --- | --- | --- | --- |
| `service/telemetry.go:30 IngestEvents` | 单事务 + CTE（`:85`–`:154`） | 可接受（单事务原子） | 批量事件入库在一条 CTE 语句内完成，错误全检查并传播；无跨语句半截。 |
| `service/mail.go:89-111 ensurePeriodicMails` | 单条 CTE 一 Exec（在 `ListMails` 读路径内） | 可接受（幂等单语句） | 按 Asia/Shanghai 自然日/周幂等补发；单语句 CTE 原子，失败时 `ListMails` 整条返回错误（fail-loud），非吞错。 |
| `service/mail.go:159-210 ClaimMail` | `Begin`→`Commit`（`:165`/`:207`） | 可接受（事务原子） | 原子领取 + `grantWallet` 同事务，错误传播；链上无半截。 |
| `service/admin.go:278 Audit` | autocommit 单条 INSERT | 可接受（有意读类豁免） | 审计写失败吞错打日志——针对读类/校验类动作，审计价值不依赖该行，失败不影响主流程（`:279-282` 有明确注释）。 |
| `service/admin.go:343 AuditTx` | 调用方事务内 | 可接受（同事务返回错误） | 钱/权限类动作（兑换码、发币、封禁、改密）审计与业务同一事务；`writeAudit` 用子查询在同语句取 username，无「读失败静默写空」半截。 |
| `service/admin.go:226 EnsureContentSeeded` | `seeder.Run` 自带事务 | 可接受（单事务种子） | 空表时调 seeder（内部事务），陈旧表只返回提示不写；非多步业务写。 |
| `service/player_account.go:306` 升级/账号写 | `Begin`→`Commit` | 可接受（事务原子） | 多条写在同一事务，Commit 检查错误。 |
| `service/adminuserdetail.go:106 AdminUserDetail` | 只读事务（`:123`–`:170`） | 可接受（同快照） | 用户行与验真统计共享 REPEATABLE READ 快照（t034 修），并发删除不再退化成矛盾 200。 |
| `service/season.go:170-191 AdminUpdateSeason` | 事务提交后失效缓存 | 可接受（提交后 best-effort） | `:186-189` 提交后 `seasonCache.flush` + configMemo 失效；内存操作不会失败，最坏是缓存陈旧一个 TTL，不构成半截写。 |
| `service/level_authority.go` singleflight | 无 DB 写 | 可接受（内存态） | `get()` 用 `defer` 在 loader panic 时清 `loading` 并 `close(wait)`（`:205-230`，t987 修），不会永久毒化；非事务边界问题。 |
| `service/service.go` 登录/刷新/登出（`issueTokens`） | 建号事务提交后单条写 token | 可接受（可恢复） | 建号事务提交后 `issueTokens` 在事务外单点写 refresh_tokens；失败则返回错误、用户未拿到 token，下次登录复用同一账号重试即可恢复——无「建了号却谎报成功」的半截，也无数据损坏。 |
| `service/adminapi.go` 各导出 handler `w.Write` | 无 DB 写（HTTP 响应流） | 可接受（非外部持久化） | CSV 写到 HTTP response writer，每处 `if err := w.Write(...); err != nil` 检查；是响应流不是「写库后再写文件/消息」。 |
| `service/adminapi.go` 各写 handler 提交后 `InvalidatePlayerLevels`/`flush` | 提交后内存失效 | 可接受（内存 best-effort） | `ttlCache.flush()` 为纯内存代次递增，不会失败；顺序正确（先库后缓存），失败最多陈旧一个 TTL。 |

### 静态初筛（独立复核，避免只复述前序结论）

脚本 `.workbuddy/t1003_audit.py`（gitignored，不入库）：按函数边界扫描 `internal/service/*.go`（排除 `_test.go`），统计写语句关键字（INSERT/UPDATE/DELETE）≥2 且无事务迹象（`.Tx(`/`.Begin(`/`tx.`/`Transaction()` 等）的函数。

结果：仅 2 候选，逐条读源码后均为误报——

| 候选 | 静态计数 | 误报理由 |
| --- | --- | --- |
| `mail.go:91-111 ensurePeriodicMails` | 2 | 两条 `INSERT` 关键字出现在**同一条多段 CTE** 里，由一个 `Exec` 执行，是单语句原子写，不是两条独立 Exec。脚本按关键字计数把它误判为「两次写」。 |
| `verification.go:114-127 insertVerificationSQL` | 2 | 这是一个**只返回 SQL 字符串的 helper**，两个写关键字位于互斥的 if/else 分支中，调用方一次只执行其中一条 SQL。函数自身不执行任何写，故无「同函数内两写无事务」。 |

## 门禁

- `gofmt -l .`（`laiyipao/server`）：无输出，EXIT=0（0 文件需格式化）。
- `go build ./...`：EXIT=0。
- `go vet ./...`：EXIT=0。
- `go test ./... -p 1 -timeout 1800s`：见下方测试输出（使用一次性已迁移的 laiyipao 测试库，仅本地回环占位DSN，无真值）。
- docs-integrity：见下方测试输出。

## 测试输出

全量 `go test ./... -p 1 -timeout 1800s`（`laiyipao/server`，2026-12-21，PG 为本地回环占位 DSN 指向已迁移库，无真值）：

```
ok  	github.com/laiyipao/server/cmd/alertcheck	(cached)
ok  	github.com/laiyipao/server/cmd/api	0.234s
?   	github.com/laiyipao/server/cmd/loadtest	[no test files]
ok  	github.com/laiyipao/server/cmd/migrate	4.316s
ok  	github.com/laiyipao/server/cmd/playertest	11.523s
ok  	github.com/laiyipao/server/cmd/prune	13.999s
ok  	github.com/laiyipao/server/cmd/seed	4.667s
ok  	github.com/laiyipao/server/cmd/smoke_restore	2.522s
?   	github.com/laiyipao/server/cmd/tygen	[no test files]
ok  	github.com/laiyipao/server/cmd/vectors	(cached)
?   	github.com/laiyipao/server/internal/apitypes	[no test files]
ok  	github.com/laiyipao/server/internal/auth	(cached)
ok  	github.com/laiyipao/server/internal/config	0.048s
ok  	github.com/laiyipao/server/internal/domain	8.613s
ok  	github.com/laiyipao/server/internal/httpapi	475.025s
ok  	github.com/laiyipao/server/internal/httpapi/httperr	0.587s
ok  	github.com/laiyipao/server/internal/seeder	20.566s
ok  	github.com/laiyipao/server/internal/service	949.480s
ok  	github.com/laiyipao/server/internal/store	125.825s
ok  	github.com/laiyipao/server/internal/testutil/scratchdb	1.201s
ok  	github.com/laiyipao/server/internal/tygen	(cached)
?   	github.com/laiyipao/server/migrations	[no test files]
GOTEST_EXIT=0
```

`-p 1` 说明：全包并行共享同一测试库时出现过 40P01 deadlock，故固定串行；service 包 ~949s、httpapi ~475s 属该库既有慢测试，非本轮引入。

`docs-integrity`（`scripts/check-docs-integrity.mjs`）：

```
docs-integrity: 59 份 solutions，59 份有 module 字段，校验 67 个 module 路径、51 个正文路径、18 条互链，失效 0；tracked 7807 个文件、.tmp-* 临时产物 0；规模指标校验 5 项
DOCS_INTEGRITY_EXIT=0
```

## 收尾

- 本轮零代码改动：无真缺陷即无可修面，故无失败注入测试/注入反证对象（前序同类审计 t564/t071/t033 亦按此口径交表）。
- 审计覆盖面与前序结论一致；后续若出现新的跨介质写路径（如引入消息队列/文件落盘），需重新评估「无补偿/outbox」维度。
