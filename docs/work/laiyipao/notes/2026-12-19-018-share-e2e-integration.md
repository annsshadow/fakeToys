# 2026-12-19 018 分享链路真实路由端到端集成验证（t405）

## 结论先行

**功能端点链完整、无产品代码缺口**：t386 生成的分享码经真实路由可生成、可解析、
可回到关卡，鉴权/错误映射/签名校验/关卡校验全部正确。**唯一实证缺口是
`internal/httpapi` 包内此前 0 条 share 端到端测试**（只有 service/domain 单测层覆盖），
即「整条 HTTP 链路没有被测试证明过」。本次修复 = 补齐 8 条真 app + 真库 + 真中间件
的 e2e 测试，并用 mutation 验证其可证伪。未改任何产品代码（临时 mutation 已恢复）。

## 取证：入口页 → 端点 → 动作 → 落点（file:line）

| 环节 | 位置 | 事实 |
|---|---|---|
| 路由挂载 | `laiyipao/server/internal/httpapi/routes.go:131-133` | `v1.Group("/share", requireUser(s.Svc))`；`GET /card/:levelID`→`shareCardGet`；`POST /resolve`→`shareResolvePost` |
| 生成 handler | `laiyipao/server/internal/httpapi/share.go:16-26` | `Atoi(levelID)` 非法→400 bad_input；`GenerateShareCard(ctx, userIDFrom(c), levelID)`；`c.JSON(card)` |
| 解析 handler | `laiyipao/server/internal/httpapi/share.go:30-42` | 绑定 `{code}`；体非法→400 bad_json；`ResolveShareCard(ctx, userIDFrom(c), code)` |
| 生成 service | `laiyipao/server/internal/service/share.go:39-69` | 关卡 ID∉[1,TotalLevels]→ErrBadInput；密钥空→ErrShareSignKeyMissing；`PlayerLevel` 取关卡；业务日幂等 |
| 解析 service | `laiyipao/server/internal/service/share.go:71-97` | 密钥空→ErrShareSignKeyMissing；解码失败→ErrBadInput；关卡不存在→ErrNotFound；回显 code |
| 码格式/签名 | `laiyipao/server/internal/domain/share.go:52-100` | `base64url(payload).base64url(HMAC-SHA256)`；`hmac.Equal` 恒定时间；错误统一为 ErrInvalidShareCode，不泄漏格式/密钥 |
| 错误出口 | `laiyipao/server/internal/httpapi/httperr/httperr.go` + `classify()` | ErrBadInput→400/bad_input；ErrNotFound→404；其余→500/internal_error；响应体 `{"error":{"code","message"}}` |
| 密钥注入 | `laiyipao/server/internal/config/config.go:242,602` | `ShareSignKey`，env `SHARE_SIGN_KEY` 默认空（fail-loud，不回退弱密钥） |
| 关卡上限 | `laiyipao/server/internal/domain/levelgen.go:39` | `TotalLevels = 100` |

### 分享码是否可分享给好友 / 是否有死开关

- 码是确定性字符串（payload + HMAC），**解析方只需码本身**，`ResolveShareCard`
  的 `userID` 只从解析者令牌取（写埋点用），不参与码校验 → **任意登录用户可解析他人
  分享的码**，分享给好友链路成立。
- 无「邀请奖励 / 来源归因」死开关或空实现：t386 note 明确不含任何分享奖励，
  分享者身份只做 `share_code_create` 埋点；无微信 SDK 依赖。

### 关于「过期码」口径（重要）

t386 设计（`docs/work/laiyipao/notes/2026-12-19-012-share-minimal.md` §3）里分享码
的 `BusinessDay` **只用于「同日同关卡幂等稳定」**，**没有 TTL/过期语义**。
因此不存在「过期码」这一类别；畸形/篡改/跨签名密钥码统一 400 bad_input。
本次用 `TestE2EShareOldBusinessDayStillValid` 以 2020-01-01 业务日的合法签名码
实证「仍返回 200」，把「无 TTL」固定为可回归验证的口径，避免后人误加过期判断。

## 缺口判定

- 端点存在且前端有调用（t387 落地页接 `/share/resolve`，t394 已补玩家端入口）——
  非「端点 0 调用」类缺口。
- 生成后有展示与复制/跳转动作（t394 已落地）——非「生成后无动作」类缺口。
- **实证缺口**：`internal/httpapi` 包内 share 相关测试此前为 0；HTTP 层的路由挂载、
  中间件顺序、JSON tag、错误码映射从未被测试覆盖。这是可证伪的真实缺口，故补 e2e。

## 实现（仅新增测试文件）

新增 `laiyipao/server/internal/httpapi/routes_share_e2e_test.go`（8 条 e2e）：
`newShareE2E` 复用现有 `newE2EWith` 夹具注入测试签名密钥（不污染进程级 env）。

| 测试 | 覆盖 | 断言 |
|---|---|---|
| `TestE2EShareChainGenerateResolve` | 主链 生成→解析→关卡 | 200；code 形状 `payload.sig`；level_id=7；title/cover 非空；解析回显 code + level_id=7 |
| `TestE2EShareTamperedCode400` | 篡改码 | 400 bad_input；消息不含码/密钥/HMAC/base64 |
| `TestE2EShareMalformedCode400` | 5 种畸形码 | 统一 400 bad_input |
| `TestE2EShareWrongKeyRejected400` | 跨密钥码 | 400 bad_input（证明 HMAC 校验真实生效） |
| `TestE2EShareBadLevelID400` | abc/0/101/-1 | 400 bad_input |
| `TestE2EShareRequiresUser401` | 两条路由无令牌 | 401 |
| `TestE2EShareMissingKeyFailLoud` | 密钥空 | 生成/解析均 500 internal_error（不回退弱密钥） |
| `TestE2EShareOldBusinessDayStillValid` | 旧业务日合法码 | 200 level_id=9（固定无 TTL 口径） |

## 请求链：状态码与响应字段（真库实测）

| 请求 | 状态码 | 响应字段 |
|---|---|---|
| `GET /api/v1/share/card/7` | 200 | `{code, level_id:7, title, difficulty, cover}` |
| `POST /api/v1/share/resolve {code}` | 200 | `{code(回显), level_id:7, title, difficulty, cover}` |
| 篡改/畸形/跨密钥码 resolve | 400 | `{"error":{"code":"bad_input","message":"分享码无效"}}`（无内部信息泄漏） |
| 非法 levelID | 400 | `{"error":{"code":"bad_input",...}}` |
| 无令牌（两条路由） | 401 | `{"error":{"code":"login_required",...}}` |
| 密钥缺失 | 500 | `{"error":{"code":"internal_error",...}}` |

## RED → GREEN（mutation 验证可证伪）

- mutation：临时在 `share.go:25` 前插入 `card.LevelID = 0`，跑定向测试。
- **RED**（`go test ./internal/httpapi -run TestE2EShareChainGenerateResolve -count=1 -v`）：

  ```
      routes_share_e2e_test.go:85: 生成回包 level_id=0，期望 7
  --- FAIL: TestE2EShareChainGenerateResolve (0.13s)
  FAIL
  RED_EXIT=1
  ```

- 恢复 mutation（确认 `share.go` 无 `TEMP-MUTATION` 残留）。
- **GREEN**（`go test ./internal/httpapi -run TestE2EShare -count=1`）：

  ```
  ok  	github.com/laiyipao/server/internal/httpapi	0.706s
  GREEN_EXIT=0
  ```

## 门禁输出（退出码）

| 命令 | 结果 | 退出码 |
|---|---|---|
| `go test ./internal/httpapi -run TestE2EShare -count=1` | ok（8 条全过） | 0 |
| `go test ./internal/domain -run 'Test.*Share'` | ok | 0 |
| `go test ./internal/service -run 'Test.*Share'` | ok | 0 |
| `go build ./...` | 无输出 | 0 |
| `gofmt -l internal/httpapi/routes_share_e2e_test.go internal/httpapi/share.go` | 无输出（干净） | 0 |

测试库：一次性 `postgres:16-alpine` 容器（loopback + 占位口令），`CREATE DATABASE laiyipao`
→ `cmd/migrate` → `cmd/seed` → `TEST_DATABASE_URL` 指向该库跑 e2e；验证后已删除容器。
真值/`.local.keys` 未触碰；未改 git（无 add/commit/push）。

## 关键结论

真实路由端到端链路**已接通且行为正确**，无功能缺口；本次补齐了此前缺失的 HTTP 层
e2e 证据，并用 mutation 证明测试可证伪。分享码「无 TTL」口径已用测试固定。
