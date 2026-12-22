# R? t960 laiyipao 授权/越权审计（IDOR、归属校验、admin 中间件覆盖）

- 任务：t960（2026-12-21）
- 范围：`laiyipao/server` 全部 httpapi 路由 + handler 内归属校验 + admin 中间件覆盖
- 结论：**生产代码 0 个 IDOR 候选**（全部 id 型接口都用 token 里的 user_id 约束 SQL）；
  发现 1 个**守卫缺口**（邮件领取没有跨用户 IDOR 用例），补进门禁矩阵并做了注入反证。
- 只读审视，未修业务代码；改动只有测试（见「改动」）。

## 1. 鉴权中间件矩阵

| 族 | 中间件 | 取证 |
|---|---|---|
| 公开 | 无 / 限流 | `/healthz`、`/readyz`、`/metrics`（仅 `METRICS_ENABLED=true` 时注册，routes.go:75-80）、`GET /api/v1/config`、`/api/v1/leaderboard`、`/api/v1/announcements`、`POST /api/v1/auth/{guest,wechat,refresh,login}`、`POST /api/v1/admin/login` |
| 半公开 | `optionalUser` | `GET /api/v1/me/advice/action`：只读；有效 token 才写 user_id（middleware.go:430-440） |
| 玩家 | `requireUser` | `/events/batch`、`/share/*`、`/mail/*`、`/me/*`、`/wallet/*`、`/levels/:id`、`/battle/*`、`/mastery/*`、`/tasks/*`、`/shop/*`、`/signin/*`、`/redeem/*`、`/diagnose/*`、`/defenses/*` |
| 管理端 | `requireAdmin`（组级，routes.go:349） | 全部 `/admin/*`；写操作再加 `requireWritable()`（fail-closed 白名单 `admin`/`ops`，middleware.go:373-382） |

- `requireUser`（middleware.go:412-425）→ `ResolveUser`（service.go:967-1007）：JWT 验签 + `claims.Kind=="user"` + 查 `users.status`（封禁即时生效），`user_id` 只写 Locals。
- `requireAdmin`（middleware.go:342-356）→ `ResolveAdminSession`（admin.go:126-167）：`Kind=="admin"`、`sid` 非空、`admin_tokens JOIN admin_users` 校验吊销/过期/停用，role 取自库；`adminIDFrom` 只读 Locals。
- 管理端两处例外都有据：`/admin/logout`（会话生命周期，注释豁免）、GET 只读端点；`admin_auth_coverage_test.go` 遍历路由断言 admin 族未授权 401/403。
- handler 入参：grep `Query("user...")` / `json:"user_id"` 入参 **0 命中**；所有接口从 Locals 取用户。

## 2. 公开路由是否泄露敏感数据

- `/config`、`/leaderboard`、`/announcements`：公开内容/聚合，无 token、无个人信息。
- `/announcements` 只返回 `WHERE published`（announcement.go:66-71），草稿绝不出现。
- `/metrics` 默认不注册；启用时是运维指标。
- 登录类接口按凭据返回本账号 token，不接受 user id 参数。

## 3. handler 归属校验（逐资源）

| 资源 / 接口 | 归属证据 |
|---|---|
| `GET /me/battles/:id` | economy.go:1452 `WHERE id=$1 AND user_id=$2` → ErrNotFound |
| `GET /battle/:id/replay` | economy.go:1603-1618，玩家路径 `AND br.user_id=$2`；`AdminGetReplay` 是独立方法（注释：归属是权限不是开关）；不存在与越权同码 |
| `POST /me/gems/:id/{wash,equip,unequip}` | gems.go:302 `FOR UPDATE` 带 user_id；UPDATE :322/:469/:492 同样带 user_id |
| `POST /me/skills/:id/upgrade` | loadout.go:210 `WHERE user_id=$1 AND skill_id=$2 FOR UPDATE`，UPDATE :230 同条件 |
| `POST /tasks/:id/claim` | game.go:1537-1539 + UPDATE :1558-1560 同条件并查 RowsAffected |
| `POST /mail/:id/claim` | mail.go:171-175 `WHERE m.id=$1 AND m.user_id=$2 ... FOR UPDATE OF m SKIP LOCKED`；INSERT :193-197 带 user_id |
| `DELETE /me/presets/:id`、`PUT /me/presets/:id/current` | presets.go:226、:247-253 均带 user_id |
| `POST /battle/:id/abandon` | battleabandon.go:54-55、:79-80 |
| `POST /battle/settle` | game.go:258-260 `battle_tokens WHERE id=$1 AND user_id=$2` |
| `POST /battle/verify` | verification.go:254 userVerifier；:196 玩家侧 `AND br.user_id=$2` |
| `POST /defenses/:id/challenge` | progression.go:1016-1023 按 defenseID 读（跨玩家是设计功能），owner → 403，护盾 → 403 |
| `GET /me/advice/action` | advice_action.go:112-124：userID==0 游客空态，其余查询 `WHERE user_id=$1` |
| 其余 `/me/*`、`/wallet/*`、`/tasks/`、`/signin/*`、`/redeem/*`、`/mastery/*`、`/defenses/` | service 层统一以 Locals 的 user_id 为条件 |

## 4. 候选与判定

- **IDOR 候选：0**。没有发现「请求参数可指定他人 id 且未校验归属」的生产代码路径。
- **守卫缺口（不是生产缺陷）**：邮件领取 `POST /api/v1/mail/:id/claim` 的跨用户归属没有被既有 IDOR 矩阵覆盖。
  既有守卫：`security_gate_test.go`（fwd/rev/adm 三向）、`routes_idor_matrix_e2e_test.go`（列表隔离、path id 双向、token-only 写、挑战跨玩家）、`admin_auth_coverage_test.go`、`ownership_scan_test.go`。
- 处理：在 `security_gate_test.go` 的 cases 表新增 `go|idor|mail-claim`（both），实现 `caseMailClaim` + `mkMailbox`：
  - A/B 各建一封邮件（`mailboxes` 行带 user_id，`reward_json='{"coin":1}'`）；
  - 三向：攻击者用对方 mailbox id 领取，断言 `mail_items` 中该 mailbox 没有 claimed 行；
  - 正常：fwd/rev 都是 `400 邮件不存在或已领取`，对方邮件未动；adm 方向管理员令牌 401 判 PASS。

## 5. 注入反证

- 基线：`internal/service/mail.go` SHA256 `1B6B50CE795C50F32E3EB872B4F60F176C6B7BF2562CBE71389E23AFCA26304D`。
- 注入：把 :173-174 的归属条件改成
  `LEFT JOIN mail_items i ON i.mailbox_id=m.id AND i.user_id=$2`
  `WHERE m.id=$1 AND COALESCE(i.claimed,false)=false`
  （即丢掉 `m.user_id=$2`，join 用攻击者 id）。
- 预期/实测：`[LEAK] go|idor|mail-claim fwd=LEAK(对方邮件被领取（越权写成功）) rev=LEAK(...)`，`NEW-FAIL`，`--- FAIL: TestSecurityGate`。
- 还原后 SHA256 与基线一致（`1B6B50CE...304D`），门禁复绿。

## 6. 门禁

| 门禁 | 命令 | 结果 |
|---|---|---|
| gofmt | `gofmt -l internal/service/mail.go internal/httpapi/security_gate_test.go` | 无输出 |
| go vet | `go vet ./...` | 0 |
| 安全门禁 | `go test ./internal/httpapi -run TestSecurityGate -v`（含新用例） | PASS，`mail-claim fwd=PASS(拒绝 status=400，对方邮件未动) rev=PASS(...) adm=PASS(管理员令牌被拒 status=401)` |
| 全量测试 | `go test ./... -p 1 -timeout 30m`（PG 容器 `lai-t913-pg`，`TEST_DATABASE_URL=postgres://postgres@127.0.0.1:<port>/laiyipao?sslmode=disable`） | EXIT=0；httpapi 432.402s、service 873.603s、domain 7.682s，其余包 ok/cached |
| admin 定向 vitest | `pnpm exec vitest run tests/UsersView.test.ts tests/api-index.test.ts`（未改 admin，定向跑） | 2 files / 96 tests passed |
| docs-integrity | `node scripts/check-docs-integrity.mjs`（仓库根） | EXIT=0：58 份 solutions、失效 0、tracked 7731、.tmp 0 |

## 7. 改动

- `laiyipao/server/internal/httpapi/security_gate_test.go`：cases 表 + `caseMailClaim` + `mkMailbox`。
- `docs/work/laiyipao/notes/2026-12-21-t960-authorization-audit.md`（本文件）。
- 业务代码 0 改动。
