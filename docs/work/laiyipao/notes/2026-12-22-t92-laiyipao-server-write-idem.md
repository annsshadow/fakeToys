# t92：后台写端点幂等性核查（资源发放 / 防线删除）

- 任务：t92（laiyipao-dev），复核：t93
- 范围：`laiyipao/`；HEAD `8cb8c706f`（t88）
- 时间：2026-12-22
- 来源：t88 admin 发现 UsersView 发资源、DefensesView 删除可重复点击；admin 已加在途守卫，服务端幂等性待查。

## 1. 取证（路由 / handler / SQL）

| 端点 | 位置 | 幂等机制 |
| --- | --- | --- |
| `POST /admin/users/:id/grant` | `routes.go:388`（requireWritable）→ `handlers_admin.go:555-593` | 读 `Idempotency-Key`（`handlers_admin.go:598-608`）：无键走 `AdminGrantCurrency`（`stats.go:951-988`，**不去重**）；有键走 `AdminGrantCurrencyIdem`（`stats.go:1037-1066`）→ `RunIdempotent`（`idempotency.go:68`） |
| `DELETE /admin/defenses/:id` | `routes.go:419` → `AdminDeleteDefense`（`adminapi.go:758-786`） | 单事务：审计快照 + `DELETE WHERE id`，`RowsAffected == 0` → `ErrNotFound` |
| `DELETE /me/defenses`（玩家） | `routes.go:338` → `DeleteMyDefense`（`progression.go:833-842`） | `DELETE WHERE owner_id`，0 行 → `ErrNotFound` |

`RunIdempotent` 的语义（`idempotency.go` 头注释）：同键同指纹 → 重放已存响应；同键不同指纹 → `ErrIdemConflict`；
业务失败整体回滚；并发时 `INSERT ... ON CONFLICT DO NOTHING` 落空 → 回查并按指纹判定。指纹 = `userID + "|" + 原始 body`。
服务端目前只在发币、商城购买、洗宝石、升级技能、合成技能这 5 类写端点消费 `Idempotency-Key`（`routes.go` 的 `*Idem` 路由）。

## 2. 实测（Docker PG 127.0.0.1:55470；临时探针已删除）

| 场景 | 结果 |
| --- | --- |
| 无键发币 ×2 | coin **+200**（两次都执行；R86 既有契约） |
| 同键发币 ×2 | 第二次重放，coin **+100** |
| 同键并发发币 ×2 | 一个执行、一个重放，两者 `err=nil`，coin **+100** |
| 防线删除 ×2 | 第二次 `ErrNotFound`（资源不存在: 防线 N 不存在），审计 **1** 条 |
| 并发防线删除 ×2 | 一成一 `ErrNotFound`，审计 **1** 条 |

## 3. 结论：服务端机制正确，真实缺陷在 admin 的幂等键生命周期

- 服务端：带稳定键的发放绝不二次发放（串行/并发都验证）；防线删除天然至多一次副作用。**未改 server 生产代码。**
- admin：`grantUser`（`admin/src/api/index.ts:443-449`，t92 前）每次调用都 `newIdempotencyKey('grant')`。
  网络断连或 5xx 时请求可能已落库而响应丢失，重试同一笔会换新键 → 服务端当成第二笔发放。
  这正是「重复点击发两笔」在服务端的真实残余面：admin 的在途守卫只挡住同页面同时在途，挡不住失败后的重试。
- 防线删除：admin `deleteDefense`（`admin/src/api/index.ts:707-708`）不带键，也不需要；第二次删除服务端返回 404，无副作用。

## 4. 改动

### 4a. admin（必要且同目录提交）

- `laiyipao/admin/src/api/index.ts`：`grantUser` 增加模块级 `grantRetryKeys`（intent = `${id}|${currency}|${amount}`）：
  失败且 `status === 0 || status >= 500`（结果不确定）时保留键，下一次同意图调用复用；成功或 4xx（确定未落库）删除键。
  两次独立发币仍是两个键。
- `laiyipao/admin/tests/api-index.test.ts`：`it.each([0, 503])` 重试复用键；400 重试换新键。

### 4b. server 守卫用例（只加测试，不改生产代码）

- `laiyipao/server/internal/service/admin_write_idem_t92_test.go`：
  `TestAdminGrantCurrencyIdemConcurrentCreditsOnce`（同键并发只加 100、流水 1、审计 1、恰一个重放）、
  `TestAdminDeleteDefenseDuplicateHasSingleSideEffect`、`TestAdminDeleteDefenseConcurrentHasSingleSideEffect`（一成一 404、审计 1）。

## 5. 验证（命令与实际结果）

环境：Go 1.26.3 + 模块缓存 go1.26.12 工具链；PostgreSQL 16（Docker `lai-t61-pg`，127.0.0.1:55470）。

| 命令 | 结果 |
| --- | --- |
| `pnpm exec vitest run tests/api-index.test.ts`（admin，先红） | 2 failed（status=0 / 503）/ 40 passed |
| 同上（实现后） | **42 passed** |
| `pnpm exec vitest run`（admin 全量） | **94 files / 1078 passed，2 skipped，0 failed**，52.62s |
| `pnpm run type-check`（vue-tsc） | 干净 |
| `pnpm run type-check:test`（tsc vitest） | 干净 |
| `go vet ./internal/service` | 干净 |
| `go test ./internal/service -run 'TestAdminGrantCurrencyIdemConcurrentCreditsOnce|TestAdminDeleteDefenseDuplicateHasSingleSideEffect|TestAdminDeleteDefenseConcurrentHasSingleSideEffect' -count=1 -v` | **3/3 PASS**，ok 11.643s |
| 全量 `go test ./internal/service`（隔离 worktree：HEAD 8cb8c706f + 本测试文件；库 `t92_full_check` 迁移+灌种） | **ok 1108.074s，0 FAIL** |

## 6. 遗留风险

- 键只存在内存里：刷新页面、换标签页、换设备后无法复用；服务端无法识别「同一业务意图」。
  彻底解决需要业务幂等键（如运营录入单号）或服务端短期去重窗口（同 admin+user+currency+amount 在 N 秒内拒绝），
  后者会误伤合法的连续两笔相同发放，故本次未做。
- 无键的 legacy 发放路径仍不幂等（R86 契约，老客户端零影响）；admin 现在总是带键。
- 防线删除的并发安全依赖 `DELETE` 的行锁与可见性，没有额外唯一约束参与；审计与删除同事务（r75 已覆盖回滚）。
