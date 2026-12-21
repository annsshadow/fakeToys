# t110：玩家/公开端点鉴权与资源归属专项核查

- 任务：t110（laiyipao-dev），复核：t111（laiyipao-verify）
- 范围：`laiyipao/server`、`docs/work/laiyipao/notes`
- 基线：HEAD `0602b3d8f`（工作树另有其他成员未提交改动，未触碰）
- 时间：2026-12-22
- 来源：captain 派单。与 t29（admin 写端点只读边界）不重复：本 note 只覆盖玩家端点与 public 组。

## 1. 方法

1. 从 `internal/httpapi/routes.go`（1504 行）枚举全部路由并分组：public（无鉴权）/ `requireUser` / `optionalUser` / admin。
2. 每个资源型端点沿 handler → service → SQL 追一遍，判断三条：
   - SQL 是否同时带资源主键与 `user_id/owner_id` 归属谓词；
   - handler 是否只从 `c.Locals("user_id")` 取身份，绝不从 query/body/path 取；
   - 令牌是否经 `ResolveUser`（JWT 校验 + kind + 封禁状态）。
3. 读类做全局扫描（所有 handler 里 `user_id` 的来源），写类核对条件更新/行锁/幂等键。
4. 复核既有 e2e 矩阵与安全门测试，确认每条结论都有可重跑的钉住用例。

## 2. 路由面（分组）

| 组 | 位置 | 鉴权 |
| --- | --- | --- |
| `/auth/guest` `/auth/wechat` `/auth/refresh` `/auth/login` | routes.go:95 起 | 无令牌，per-IP + global 限流 |
| public：`GET /config` `/leaderboard` `/announcements` | :111-120 | 无 |
| `GET /me/advice/action` | :124 | optionalUser（只读，游客诚实空态） |
| `/events` `/share` `/mail` `/me/*` `/wallet` `/battle/*` `/mastery` `/tasks` `/shop` `/signin` | :127-273 | requireUser |
| `POST /logout` `/password` `/upgrade` `/nickname` | :292-322 | requireUser；logout 刻意不限流 |
| `/redeem` | :326-328 | requireUser + per-IP + global |
| `/diagnose` | :330 | requireUser |
| `/defenses` | :333-339 | requireUser（save/challenge 限流，DELETE 无显式限流） |
| admin | :342/:349 | requireAdmin / requireWritable |

## 3. 逐类证据

### 3a. 中间件与令牌

- `requireUser`（middleware.go:412-425）：Bearer → `ResolveUser` → `Locals("user_id")`；失败统一 401。
- `optionalUser`（:430-440）：仅对无效令牌忽略，注释限定只读；全仓只有 `:124` 使用。
- `bearerToken`（:443-453）只认 `Authorization: Bearer`；`userIDFrom`（:681-688）只读 Locals，缺失返回 0，从不读 query/body。
- `ResolveUser`（service.go:967）：`JWT.Verify` → `claims.Kind == "user"` → `SELECT status FROM users WHERE id = $1`（用调用方 ctx）→ 封禁返回 `ErrForbidden`。
- refresh 轮换（service.go:617）：事务内条件吊销 + 插新 token，0 行即 401；登出（:775）先锁用户行，再吊销该用户全部 refresh token 并轮换 guest token。
- 钉住：`TestResolveUserTokenKinds`、`TestRefreshTokenRotation`、`TestRefreshBannedUser`、`TestRefreshRotationIsAtomic`、`TestResolveUserPropagatesCallerContext`、`TestResolveUserHonoursCancellation`、`TestE2EBannedUserRejected`、`TestE2EMeProfileAndLogoutRotatesCredential`、`TestLogoutRevokesAllRefreshTokens` 系列、`TestChangePasswordRevokesRefreshTokens`。

### 3b. 资源归属（IDOR）

| 资源 | 入口 | 归属判据 | 结论 |
| --- | --- | --- | --- |
| 邮件领取 | `POST /mail/:id/claim`（mail.go:22） | ClaimMail（mail.go:161）事务内 SELECT 在 :171-175：`WHERE m.id=$1 AND m.user_id=$2 … FOR UPDATE OF m SKIP LOCKED`，条件写 mail_items，同事务发奖 | 他人邮件与已领取同为 400，不泄露存在性 |
| 战报回放 | `GET /battle/:id/replay` | `enforceOwner` 追加 `AND br.user_id = $2`；无令牌 userID=0 → 404 | 安全 |
| 战果校验 | `POST /battle/verify` | `compareAndRecord`（verification.go:190-198）玩家侧对 battle_records 追加 `AND br.user_id = $2`（:196），admin 侧按设计不加 | 安全 |
| 结算/放弃 | `POST /battle/settle` `/battle/abandon` | game.go:260/:492、battleabandon.go:47 均带 `AND user_id=$2`；结算单次消费 `used_at IS NULL` | 安全 |
| 我的战报 | `GET /me/battles/:id` | 查询 `WHERE id=$1 AND user_id=$2` | 安全 |
| 预设 | `/me/presets*` | Delete `WHERE id=$1 AND user_id=$2`；SetCurrent `WHERE id=$2 AND user_id=$1`；Save 在用户行锁下限额 | 安全 |
| 宝石 | `/me/gems/:id/equip` 等 | 先按 user_id 校验拥有再写 | 安全 |
| 装备 | `PUT /me/equipment` | equipment.go:193 先 `WHERE user_id=$1 AND equipment_id=ANY($2)` | 安全 |
| 防线保存/删除 | `/defenses` | Save 先 ownership 校验，upsert `ON CONFLICT (owner_id)`，工事同事务按 user_id 删插；Delete `WHERE owner_id=$1` | 安全 |
| 防线挑战 | `POST /defenses/:id/challenge` | 按 id 读防线（设计上打他人防线）、自打 403、护盾 403、有序锁 + 次数上限 | 非 IDOR |
| 离线奖励 | `/me/offline-reward/claim` | 行锁 `FOR UPDATE`，同事务发奖 + 更新 | 安全 |
| 转正/改密/昵称 | `/me/upgrade` `/password` `/nickname` | 全部只作用 `id = userID`；转正条件写 `AND password_hash IS NULL`；改密 CAS 旧哈希并吊销 refresh | 安全 |
| 榜单/进度类 | `/me/rank` `/me/stars` `/me/challenges` `/me/defense/challenges` | 均 `WHERE user_id/owner_id/challenger_id = $1` | 安全 |

钉住：`routes_idor_matrix_e2e_test.go:77/187/276/429` 四个矩阵用例（读隔离、带 id 写、路径 id 双向判据、纯令牌写），`security_gate_test.go:948` caseMailClaim、`:997` caseBattleReplay，`TestConcurrentClaimMailGrantsOnce`，`routes_advice_action_ownership_e2e_test.go:45/106/129`。

### 3c. public 组

- `GET /config`（routes.go:830）：`GameConfig`（service.go:1590-1639）只有游戏内容与 server_time，无密钥；`?if_version=` 命中返回 304。
- `GET /leaderboard`（:1186）：kind 必须显式存在且合法，limit 严格解析，service 再 clamp；只返回 id/昵称/头像/分数（榜单本就要展示）。
- `GET /announcements`（:1233）：`WHERE published`，limit 夹到 [1,20]，带缓存。
- `GET /me/advice/action`（:124）：optionalUser，只读；游客走诚实空态（`TestE2EAdviceActionHonestEmptyStates`）。

### 3d. 写端点重放/限流

- 战斗 token 单次消费（`used_at` 条件更新）；商店购买、升级/合成技能、洗宝石、发币走 `Idempotency-Key`（`RunIdempotent`，键空间按 userID 隔离，见 economy.go:1010-1035）。
- 登录/刷新/兑换/战斗/防线挑战/邮件领取等都有 per-IP 或 per-user 限流；`/logout` 刻意不限流（安全动作）。
- 无显式限流的写：宝石装备/卸下、预设增删、防线删除、改密。前四者语义幂等且有唯一约束/上限；改密要有效 access token + 原密码且每次 bcrypt，风险有界。未改动。

### 3e. 绕过中间件直读

- 全局扫描 `user_id`：写 Locals 只在 middleware.go:422/:435；`json:"user_id"` 只出现在 DTO（domain/share.go:51、service/economy.go:77、service/mail.go:29 等），没有 handler 从 query/params/form/body 取身份。
- 对 service 层所有带 `userID` 参数且含 SQL 的函数做启发式扫描：未发现函数体不使用 `userID` 的。

## 4. 实跑证据（本轮，隔离 worktree + Docker PG）

- worktree：`C:/Users/user/AppData/Local/Temp/opencode/t110-wt`（detach HEAD `2ed724c1a`，即 amend 前的 `ed719d220`，代码与 `0602b3d8f` 相同，只多本 note）；库：Docker `lai-t61-pg`（127.0.0.1:55470），`TEST_DATABASE_URL` 指向测试库。
- `go test ./internal/httpapi -run TestE2EIDORMatrix -count=1 -v` → **4/4 PASS**（ReadIsolation、IDBearingWrites、PathIDDoubleSided、TokenOnlyWrites，ok 12.667s）。
- `go test ./internal/httpapi -run "TestSecurityGate$" -count=1 -v` → **30/30 条 [PASS]，0 LEAK，0 UNVERIFIED**（ok 4.994s）。其中：`go|idor|mail-claim` fwd/rev 均 400 且对方邮件未动、adm 401；`battle-replay/verify/detail`、`gems-wash/equip/unequip`、`presets-*`、`wallet-inject`、`orders/purchases/redemptions-list`、`signin-inject` 全部双向拒绝且受害者零变化；admin 幂等键重放同字节、keyset 分页无重无漏。
- 结论不变：没有高置信、可闭环的鉴权/归属缺口需要本轮修。
## 5. 结论

- 本轮未发现「有证据且可闭环」的鉴权/归属缺口：玩家端点与 public 组的身份来源、SQL 归属谓词、令牌校验、写端点单次消费/幂等均有代码与 e2e 用例双重证据。
- **未改生产代码，未加新测试**（已有测试覆盖上述每类判据，不重复造用例）。本 note 是唯一交付物。
- 与 t29 的 admin 边界不重复：t29 看 admin 写端点；本 note 看玩家端点与 public 组。

## 6. 遗留风险（有界，非本轮可闭环）

1. `GET /leaderboard` 公开 user_id/昵称/头像：产品设计所需（挑战他人防线要 user id），非越权；收敛需产品决策。
2. 改密吊销 refresh token，但已签发的 access token 在 TTL 内仍有效：无状态 JWT 的固有取舍（短 TTL 缓解）。
3. 无显式限流的幂等写端点（3d）：当前有界；若未来语义不再幂等需补限流。
4. IDOR 矩阵是带库 e2e（需要 PostgreSQL），无库环境下会被跳过；结论依赖 DB gate 的 CI 跑。

## 7. t117 追加：把注入反证固化为常驻守卫

t111 复核确认「无缺口」有测试支撑，但那两次注入是手工做的。本单把它固化为常驻
带库用例 `laiyipao/server/internal/httpapi/routes_authz_owner_guard_e2e_test.go`，
并补一条 optionalUser 组的越权反证。

- 新增用例（都带正向对照，避免「一律 404」也能过）：
  - `TestAuthzOwnerGuardMailClaim`：A 领 B 的邮件必须 400 `bad_input`（与「不存在」
    同一错误，不给预言机），A 钱包不变、`mail_items` 不落行；对照是 B 本人能领到 +1。
  - `TestAuthzOwnerGuardBattleReads`：A 对 B 的战报 verify / detail / replay 全 404，
    `replay_verifications` 不落行；对照是 B 本人三条路径 200 且 `matched=true`。
  - `TestAuthzOwnerGuardOptionalUserQueryIsNotIdentity`：A 令牌 + `?user_id=B` 仍按 A 的
    空历史回答（`NO_HISTORY`），匿名 + `?user_id=B` 仍 `NOT_AUTHENTICATED`；对照是 B
    本人有 3 场战报时能走到「有历史」分支。
- 注入反证（隔离副本里临时改生产代码，跑完即还原；改的四个文件都不在共享树未提交
  改动之列，内容即 HEAD）：
  - ClaimMail SELECT 去掉 `AND m.user_id=$2` → 用例 FAIL：`want 400，got 500`
    （`expected 1 arguments, got 2`，与 t111 观察到的 [UNVERIFIED] 500 同源）。
  - compareAndRecord 的 `AND br.user_id = $2` 改成恒真 → 越权验真 200，泄露
    `expected_hash`/`level_id`，FAIL。
  - MyBattleDetail 的 `user_id = $2` 改成恒真 → 越权详情 200，FAIL。
  - getReplay 的 `br.user_id = $2` 改成恒真 → 越权回放 200（含关卡与 build），FAIL。
  - `userIDFrom` 退回读 `?user_id=` → 匿名请求被当成受害者（evidence 里
    「近 7 日战报数 value:3」），FAIL。
- 全量 httpapi（detach worktree，HEAD `9fb0f7328` + 本测试，Docker PG）：
  `go test -count=1 ./internal/httpapi/` → `ok 760.570s`（全绿）。
- 行号修正（t111 低危 2）：§3b 邮件领取的 SELECT 实际在 `mail.go:171-175`；战果校验的
  归属谓词在 `verification.go:190-198`（玩家侧 :196）。§4 的 worktree 提交号已由 amend
  前的 `ed719d220` 更正为 `2ed724c1a`。
