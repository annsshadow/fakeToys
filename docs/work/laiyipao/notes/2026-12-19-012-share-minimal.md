# laiyipao 邀请/分享裂变最小闭环（合规边界内的服务端分享码）

- 日期：2026-12-19（工作树取证时间：2026-12-18）
- 任务：t386（laiyipao 服务端）
- 来源：`2026-12-18-laiyipao-online-benchmark.md` 候选 4「社交分享钩子」（合规风险：诱导分享）。captain 拍板：只做服务端确定性部分（分享码生成 + 落地页解析 + 确定性埋点），**不碰诱导分享文案、微信 SDK、外部平台能力、分享奖励**，规避合规红线。

## 1. 合规与通道取证（动手前硬门槛，带 file:line）

### 1.1 既有埋点通道现状
- 通道本体：`service.IngestEvents`（`laiyipao/server/internal/service/telemetry.go:28-158`）批量写 `client_events` 明细 + `client_events_daily` 日汇总，事件 ID 幂等、Asia/Shanghai 日界。
- 事件白名单：`domain.TelemetryEvents`（`internal/domain/telemetry.go:65-70`）恰好 10 个客户端事件；属性白名单 `TelemetryAllowedProps`（:73-84）、隐私裁剪 `SanitizeTelemetryProps`（:118-147）。
- ★**不可扩展**：`TestTelemetryAllowlist`（`internal/domain/telemetry_test.go:14-28`）逐名+计数锁定这 10 个事件。若把 `share_code_create` / `share_code_resolve` 塞进白名单，C13 权威契约测试立刻变红；而绕过白名单直写 `client_events` 又会让「晦气/伪造事件」口径失控。
- **结论**：本任务不写 `client_events`，改用 Service 进程内埋点计数（`ShareEvent` 切片 + mutex），**不引入新表**；事件名带 `share_` 前缀、确定性可证伪。生产要持久化时另开任务扩展 C13 白名单并同步改对拍测试（本任务范围外）。

### 1.2 签名密钥来源（env 注入，真值不入库）
- 配置惯例：`config.env()`（`internal/config/config.go:455-460`）读 `rawEnv`（覆盖层优先、空值回落 env）；注释明确「所有敏感项只从环境变量读取，仓库内不保存真实值」（:136-137）。
- prod 守卫 AST 扫描 `prod_guard_coverage_test.go:96-153` 只收集**非空默认值**的 `env("NAME","default")`；空默认在 :141 被跳过。
- **决策**：新增字段 `Config.ShareSignKey = env("SHARE_SIGN_KEY", "")`（空默认）。占位符 `<SHARE_SIGN_KEY>` 只出现在本文，代码与注释不含任何真实值。`GenerateShareCard` / `ResolveShareCard` 取到空串即返回 `domain.ErrShareSignKeyMissing`（fail-loud，绝不静默用弱默认密钥）。

### 1.3 无诱导分享逻辑确认
- 精确 grep `share.*reward|invite.*bonus|分享.*奖励|邀请.*奖励|分享.*得|转发`（`laiyipao/` 全仓 Go）：0 处业务命中（仅若干「转发」字样为代码注释里的"转发 domain/函数"，与分享无关）。
- 仓库已有的 `redeem_codes` / `sign_in_calendar` / `tasks` 的 reward 是签到/兑换/任务奖励，与分享没有任何调用关系，本任务未触碰。
- **本实现不含任何奖励授予路径**：分享码只编码「关卡 + 分享者 + 业务日」，解析只返回关卡摘要；不调用 wallet / grant / redeem / task 任何经济接口。

### 1.4 确定性数据来源
- 关卡摘要：`domain.LevelSummary`（`internal/domain/levelgen.go:168-184`，ID/Name/Difficulty，无封面字段 → 封面用占位符 `shareCoverPlaceholder`）。`LevelID` 合法域 `[1, domain.TotalLevels]`（100），越界 400。
- `s.PlayerLevel(ctx, id)`（`internal/service/level_authority.go:350-363`）读库失败降级到 `domain.CachedLevel(id)`（纯内存），故零值 Service 的纯逻辑测试不连库也能拿摘要。

## 2. 改动文件

| 文件 | 内容 |
|---|---|
| `internal/domain/share.go`（新） | HMAC-SHA256 分享码编解码：`ShareCodePayload` / `EncodeShareCode` / `DecodeShareCode` / `ShareBusinessDay` / `ErrShareSignKeyMissing` / `ErrInvalidShareCode` / 事件名常量 |
| `internal/domain/share_test.go`（新） | 4 组纯函数测试（往返/确定性/缺密钥 fail-loud/篡改与畸形拒绝 7 子例） |
| `internal/service/share.go`（新） | 编排：`GenerateShareCard` / `ResolveShareCard` / `ShareEvent` / `ShareEvents()`；校验 levelID、取摘要、签码、记埋点 |
| `internal/service/share_test.go`（新） | 6 条可证伪测试（往返/篡改/缺密钥/埋点恰好一次/跨天时区/同日稳定） |
| `internal/service/service.go` | `Service` 加 `shareEventsMu` / `shareEvents` 两字段（进程内埋点） |
| `internal/config/config.go` | `Config.ShareSignKey` 字段 + `Load()` 里 `env("SHARE_SIGN_KEY","")` |
| `internal/httpapi/share.go`（新） | `shareCardGet` / `shareResolvePost` 两个 handler |
| `internal/httpapi/routes.go` | `v1.Group("/share", requireUser)`：`GET /card/:levelID`、`POST /resolve` |
| 本文 | 合规取证、口径、RED→GREEN、门禁与未做部分 |

## 3. 口径与决策

- **分享码格式**：`base64url(JSON payload) + "." + base64url(HMAC-SHA256(key, body))`。payload = `{level_id, user_id, business_day}`，固定结构体序列化 → 同输入同码；`user_id` 是分享者自增 id（与 telemetry 白名单里的 `token_id` 同类、非凭证），不含昵称/设备/位置等隐私字段。
- **幂等/稳定**：业务日取 `domain.ShareBusinessDay(now)`（复用 `domain.TelemetryDay` 的 Asia/Shanghai 唯一日界）。同一 `(关卡, 分享者, 业务日)` 生成稳定码（同密钥），可复现、天然去重；跨业务日自然换码。
- **跨天时区**：UTC 16:30 = 北京次日 00:30 → 业务日记为次日（测试 UTC 2026-03-10T16:30 → `2026-03-11`）。与 DAU / 留存 / 签到同一日界。
- **篡改防护**：`hmac.Equal` 恒定时间比较；格式错/坏 base64/签名不符/坏 JSON 一律归一为 `ErrInvalidShareCode` → service 翻 `ErrBadInput` → HTTP 400（`httperr.Render` 自动映射，`internal/httpapi/httperr/httperr.go:159-160`），错误信息不含密钥、码原文或内部路径，不给攻击者「格式错 vs 签名错」的区分预言机。
- **鉴权**：两条路由挂 `requireUser`；`user_id` 只从令牌取（`userIDFrom(c)`），客户端无法冒填分享者身份；解析端的 `user_id` 记为解析者，与分享者分离，便于日后区分两端。
- **无微信能力**：封面是占位符，不拼任何小程序卡片/开放平台参数，不承诺分享到微信后的行为。

## 4. RED → GREEN（原文）

### RED（先写测试，引用尚未存在的 API）
```
go test ./internal/service -run Share -count=1
# github.com/laiyipao/server/internal/service [github.com/laiyipao/server/internal/service.test]
internal\service\share_test.go:21:12: svc.Cfg().ShareSignKey undefined (type *config.Config has no field or method ShareSignKey)
internal\service\share_test.go:32:19: svc.GenerateShareCard undefined (type *Service has no field or method GenerateShareCard)
internal\service\share_test.go:43:18: svc.ResolveShareCard undefined (type *Service has no field or method ResolveShareCard)
internal\service\share_test.go:59:19: svc.GenerateShareCard undefined (type *Service has no field or method GenerateShareCard)
internal\service\share_test.go:76:15: svc.ResolveShareCard undefined (type *Service has no field or method ResolveShareCard)
internal\service\share_test.go:84:45: svc.Cfg().ShareSignKey undefined (type *config.Config has no field or method ShareSignKey)
internal\service\share_test.go:92:12: svc.Cfg().ShareSignKey undefined (type *config.Config has no field or method ShareSignKey)
internal\service\share_test.go:95:19: svc.GenerateShareCard undefined (type *Service has no field or method GenerateShareCard)
internal\service\share_test.go:95:73: undefined: domain.ErrShareSignKeyMissing
internal\service\share_test.go:98:19: svc.ResolveShareCard undefined (type *Service has no field or method ResolveShareCard)
internal\service\share_test.go:98:19: too many errors
FAIL	github.com/laiyipao/server/internal/service [build failed]
FAIL
EXIT=1
```
（测试先写、实现后补：旧代码无生成/解析端点时测试必红，满足可证伪要求。）

### GREEN（实现后，service 层）
```
go test ./internal/service -run Share -count=1 -v
[fixture] 共用库建不起来，openTestService 将退回  / postgres://postgres@127.0.0.1:5432/laiyipao?sslmode=disable：... connectex: No connection could be made ...
=== RUN   TestShareCodeRoundTrip        --- PASS
=== RUN   TestShareCodeTamper           --- PASS
=== RUN   TestShareSignKeyMissing       --- PASS
=== RUN   TestShareEventsRecordedOnce   --- PASS
=== RUN   TestShareBusinessDayTimezone  --- PASS
=== RUN   TestShareCodeStableWithinBusinessDay --- PASS
PASS
ok  	github.com/laiyipao/server/internal/service	0.033s
EXIT=0
```
（PG 未起，TestMain 退化到 dev DSN；6 条 Share 测试均为纯逻辑，不依赖库，全部通过。）

### GREEN（domain 层纯函数）
```
go test ./internal/domain -run Share -count=1 -v
--- PASS: TestShareCodeEncodeDecodeRoundTrip
--- PASS: TestShareCodeDeterministic
--- PASS: TestShareCodeMissingKeyFailsLoud
--- PASS: TestShareCodeRejectsTamperAndMalformed (7 子例：多分隔符/空载荷/空签名/坏base64/无分隔符/篡改签名/篡改载荷)
ok  	github.com/laiyipao/server/internal/domain	0.036s
EXIT=0
```

## 5. 门禁输出

| 命令 | 结果 |
|---|---|
| `cd laiyipao/server && go build ./...` | BUILD_EXIT=0（基线即 0，改动后仍 0） |
| `cd laiyipao/server && go vet ./...` | VET_EXIT=0 |
| `cd laiyipao/server && go test ./internal/service -run Share -count=1` | EXIT=0，6 PASS |
| `cd laiyipao/server && go test ./internal/domain -run Share -count=1` | EXIT=0，4 PASS（含 7 子例） |
| `gofmt -l`（改动 8 文件） | 无输出（share_test.go 首轮有一次对齐未格式化，已 `gofmt -w` 修正并复检为空） |
| `go test ./internal/config -run 'ProdGuard\|Coverage\|Secret'` | CFG_EXIT=0（新增 env 字段未触发 prod 守卫回归） |
| `go test ./internal/domain -run 'SecretsLeak\|Secret'` | DOM_EXIT=0（新增文件/占位符未触发密钥泄漏守卫） |
| `node scripts/check-docs-integrity.mjs` | 见下方「文档门禁」 |

### 文档门禁
```
node scripts/check-docs-integrity.mjs
docs-integrity: 63 份 solutions，63 份有 module 字段，校验 67 个 module 路径、51 个正文路径、18 条互链，失效 0；tracked 6901 个文件、.tmp-* 临时产物 0；规模指标校验 5 项
EXIT=0
```

## 6. 未做部分与理由

- **微信侧能力 / 分享卡片到微信**：不承诺、不实现（合规边界 + 无微信 SDK 依赖）。封面是占位符。
- **诱导分享 / 分享得奖励**：明确不引入；全仓取证无此类逻辑，本实现无奖励调用路径。
- **埋点持久化到 `client_events`**：C13 白名单被 `TestTelemetryAllowlist` 锁定 10 事件，扩展会破坏权威契约；本轮用进程内计数（不引入新表）。若产品要长期留存分享漏斗，另开任务同时扩白名单与对拍测试。
- **落地页前端**：本任务 in-scope 仅 server；`POST /share/resolve` 端点已就绪，前端接入另开任务。
- **真实密钥配置**：仓库不含真值；部署经 `SHARE_SIGN_KEY` 注入，未配置时分享端点 fail-loud（500 语义错误，非静默弱签名）。
