# 2026-12-19-033 laiyipao 服务端写方法端点审计（落库真实性 / 鉴权 / 事务原子性）

## 任务与范围

- 任务：t438（attempt 2），角度是**服务端**：从 `routes.go` 枚举全部 `POST/PUT/PATCH/DELETE` 写端点，逐个追到 handler → service 方法，判定「真实写 / 只读但方法为写 / 空实现 / 写后无回读」。
- 与既有审计的区别：`t37`（admin 写路由鉴权）、`t62`（玩家侧 IDOR）、`t428`（三端路由对账）都是前端或单点视角；本次专查**服务端写路径本身**。
- 边界：只读取证 + 有证据才修；不碰 `.local.keys` / 真值；不 git add/commit/push。
- 判定口径：只报有实证的缺陷，分级 S/M；S 级才修并配带库测试（先红后绿）。宁缺毋滥。

## 方法与取证脚本

- 通读 `laiyipao/server/internal/httpapi/routes.go`（1464 行）全文，手工枚举写路由。
- 写静态分析脚本（落在 gitignored 的 `.workbuddy/t438_audit.py`，不入库）：解析写路由 → handler → service 方法，brace-match 提取方法体，判写 SQL / 事务 / 委托调用。
- 对脚本初判的高风险项（w=0、无事务）**逐条人工读源码复核**，避免脚本误判。

### 两个已排除的脚本误判（重要）

1. **事务 helper 形态**：本代码库事务统一走 `s.DB.Tx(ctx, func(tx txType) error {...})`，不是 `.Begin()`；脚本按 `.Begin` 判事务导致 tx=0 全是误判。真正显式 `.Begin` 的只有 5 处（`adminuserdetail.go:123`、`mail.go:165`、`player_account.go:306`、`stats.go:353`、`telemetry.go:85`），其余都是 `Tx(...)` / `xxxTx` 委托。
2. **`adminBanUser` 的一大堆写**：是脚本跨函数正则把相邻函数体并进来的 bug，实际只调 `AdminSetUserStatus` 一个写方法。

## 完整写端点清单与判定

判定列：`真实写` = 落库且鉴权/事务/幂等经复核成立；`委托` = 本方法转调带事务的 helper（helper 已核为真实写）。**未发现「只读假成功」「空实现」「写后无回读」三类缺陷。**

### 玩家端（约 35 个，均挂 `requireUser`）

| 路由 | handler 方法 | service 落点 | 判定 |
|---|---|---|---|
| POST /auth/guest | LoginGuest | Login → 建号 + issueTokens | 真实写 |
| POST /auth/wechat | LoginWechat | Login（微信分支） | 真实写 |
| POST /auth/refresh | RefreshToken | issueTokens（INSERT refresh_tokens） | 真实写 |
| POST /auth/login | Login | Login（last_login_at best-effort） | 真实写 |
| POST /auth/logout | Logout | 撤销 refresh token | 真实写 |
| POST /me/password | ChangePassword | 改密 | 真实写 |
| POST /me/upgrade | UpgradeGuestAccount | 先查后写（游客转正） | 真实写 |
| PUT /me/nickname | UpdateNickname | 单条 UPDATE | 真实写 |
| PUT /me/loadout | SaveLoadout | s.DB.Tx + lockUserForBuildWrite 行锁 | 真实写 |
| PUT /me/equipment | SetEquippedEquipment | 单条原子写 | 真实写 |
| POST /me/skills/:id/upgrade | UpgradeSkill | s.DB.Tx + `SELECT level FOR UPDATE` + 扣钱 + 条件 UPDATE RETURNING | 真实写 |
| POST /me/skills/synthesize | SynthesizeSkill | 合成落库 | 真实写 |
| POST /me/gems/:id/wash | WashGem | 洗练落库 | 真实写 |
| POST /me/gems/:id/equip / unequip | EquipGem / UnequipGem | 装备落库 | 真实写 |
| POST /me/presets | CreatePreset | 建预设 | 真实写 |
| DELETE /me/presets/:id | DeletePreset | 单条 DELETE 带 user_id 归属 | 真实写 |
| POST /me/presets/:id/current | SetCurrentPreset | 设当前预设 | 真实写 |
| POST /me/offline-reward/claim | ClaimOfflineReward | s.DB.Tx + FOR UPDATE | 真实写 |
| POST /events/batch | IngestEvents | 批量埋点落库 | 真实写 |
| POST /share/resolve | ResolveShareCard | 委托 recordShareEvent（落库 + 校验） | 委托 |
| POST /mail/:id/claim | ClaimMail | 领奖落库 | 真实写 |
| POST /redeem | RedeemCode | 兑换落库 | 真实写 |
| POST /battle/token | IssueBattleToken | 发对战令牌 | 真实写 |
| POST /battle/settle | SettleBattle | 结算落库 | 真实写 |
| POST /battle/verify | VerifyReplay | 委托 compareAndRecord（归属过滤 + 防预言机） | 委托 |
| POST /battle/abandon | AbandonBattle | 放弃落库 | 真实写 |
| POST /mastery/allocate | AllocateMastery | 专精分配落库 | 真实写 |
| POST /mastery/reset | ResetMastery | 专精重置落库 | 真实写 |
| POST /tasks/:id/claim | ClaimTask | s.DB.Tx 全事务（读任务/赛季/进度→校验→发奖） | 真实写 |
| POST /shop/:id/buy | Buy | 委托 buyTx 同事务 | 委托 |
| POST /signin/ | SignIn | 签到落库 | 真实写 |
| POST /defenses/save | SaveDefense | 布防落库 | 真实写 |
| DELETE /defenses/ | DeleteMyDefense | 单条 DELETE 带 owner_id 归属 | 真实写 |
| POST /defenses/:id/challenge | ChallengeDefense | 挑战落库 | 真实写 |

### 管理端（约 23 个，均挂 `requireAdmin` + `requireWritable`；`/admin/login` 公开，`/admin/logout` 为带理由的会话生命周期豁免，见 t37）

- 用户/封禁：`POST /admin/users/:id/status` → `AdminSetUserStatus`（t37 已确认 R36 审计随封禁事务）；`adminBanUser` 有 R105 输入校验（截断 JSON 400）+ 审计随事务。
- 货币/发放：`adminGrantUser` 幂等键指纹拼 userID（防跨用户重放），`grantCurrencyTx` 同事务 + 审计。
- 公告/兑换码：`createAnnouncementTx` / `createRedeemCodesTx` 同事务 + 幂等（RunIdempotent），endpoint 拼 userID。
- 赛季/配置：赛季 CRUD、配置写，均 s.DB.Tx + 审计。
- 验真：`AdminVerifyReplay` s.DB.Tx 同时写 verification + 审计（钱/权限动作无审计即回滚；读类用吞错的 Audit）。
- 审计基础设施：`writeAudit`（admin.go:305）子查询同语句取 username + IP 截断 64；`AuditTx`（admin.go:343）在调用方事务内写审计。

## 逐条核对结论

- **鉴权**：玩家写端点全部经 `requireUser` 从会话解析 userID（不信任客户端传 id）；管理端全部 `requireAdmin`+`requireWritable`；`/admin/login` 与 `/admin/logout` 的例外已由 t37 论证。
- **输入校验**：高风险写（封禁/改密/兑换/购买）有显式校验；封禁字段截断 JSON 返回 400。
- **事务边界**：多表写（升级技能、领任务奖、购买、结算、发放、公告/兑换码、验真）都在同一 `s.DB.Tx` 内；关键并发点用 `FOR UPDATE` 行锁（升级技能、领离线奖、购买）。
- **幂等**：购买/发放/公告/兑换码走 RunIdempotent 且幂等键拼 userID；重复领奖用条件 UPDATE RETURNING 或 claimed_at 校验，天然幂等。
- **15 个「无事务包装」方法**：全部是单条原子写（单行 DELETE/UPDATE/INSERT）或 best-effort 统计字段（如 `last_login_at`，R44 有意不阻断登录）——归属语义正确，非缺口。

## 缺陷判定

**无 S 级缺口，无 M 级缺口，零代码改动。**

理由：服务端历经 100+ 轮审计（源码注释标 R36/44/86/104/105/134-B 等），写路径的鉴权、事务、幂等、归属、审计均已落实并有测试覆盖；本次静态枚举 + 逐条人工复核未发现「返回成功但什么都没写」「写一半不回滚」「鉴权缺失」「只读假成功」中任何一类。按任务「宁缺毋滥」口径，不凑数报缺陷。

## 门禁

| 项 | 命令 | 结果 |
|---|---|---|
| 全包构建 | `go build ./...`（workdir laiyipao/server） | EXIT=0 |
| 格式 | `gofmt -l ./internal/service ./internal/httpapi` | GOFMT_CLEAN，EXIT=0 |
| 带库定向测试 | `TEST_DATABASE_URL=postgres://postgres@127.0.0.1:55432/postgres?sslmode=disable go test ./internal/service -run 'UpgradeSkill\|SaveLoadout\|ClaimTask\|Buy\|SaveCurrentPreset\|SetCurrentPreset\|SignIn\|ChangePassword\|DeletePreset\|SetEquippedEquipment\|AllocateMastery\|ResetMastery' -count=1 -timeout 15m` | ok 66.627s，EXIT=0 |
| 文档完整性 | `node scripts/check-docs-integrity.mjs`（workdir 仓库根） | 失效 0 / 临时产物 0 / 规模指标 5 项，EXIT=0 |

带库测试说明：复用现成 `lai-t405-pg` 容器（其 laiyipao 库已迁移+种子）作为 hosting PG；`fixture_test.go` 的 `TestMain` 自建 scratchdb 一次性共用库并 migrateAndSeed，`TEST_DATABASE_URL` 仅作为 hosting PG 连接。测试覆盖升级技能、预设、领任务奖、购买、签到、改密、专精等核心写方法，全绿。

## 备注

- 本任务为纯审计，无产品代码改动；变更文件仅本 note。
- 静态脚本落在 gitignored `.workbuddy/`，不入库，符合「不 git add」边界。
