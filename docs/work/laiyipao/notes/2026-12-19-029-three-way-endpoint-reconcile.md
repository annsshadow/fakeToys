# 2026-12-19 三端并集对账：服务端端点 ↔ 管理端+玩家端调用

- 任务：t428（attempt 2）
- 范围：只读取证 + 产出 note；不改代码、不碰 `.local.keys`、不动 git。
- 结论：**S 级真空转 0 条，零代码改动**。另发现「守卫白名单过期」卫生问题 4 条（非真空转，不属本任务修复范围，记录待后续）。

## 1. 对账口径

三方数据源：

| 端 | 数据源 | 端点/调用数 |
|---|---|---|
| 服务端 | `laiyipao/server/internal/httpapi/routes.go:72-460`（`Register` 内全部 `Group`+`Get/Post/Put/Delete` 注册） | 135 条（含 `/healthz` `/readyz` `/metrics`） |
| 管理端 | `laiyipao/admin/src/api/index.ts` 的 `api.get/post/put/del/getBlob` + `utils/recommendation.ts` + `client.ts:83` 的 `request('GET','/admin/me')` | 62 处调用 |
| 玩家端 | `laiyipao/miniapp/src/api/client.ts` 的 `request<T>(path, opts)` 封装 + `_shared/*.ts`（r6/r7/r14）+ `utils/telemetry.ts` 的 `/events/batch` + `client.ts:580` `uni.request` 的 `/auth/refresh` | 71 处调用 |

规范化：路径参数 `:id` / `` ${id} `` → `*`；去掉查询串；去尾部 `/`；客户端相对 `BASE_URL=/api/v1`，故只比 `/api/v1` 之后部分。

## 2. 关键事实：仓库已有等价守卫且全绿

`laiyipao/server/internal/httpapi/route_consumption_test.go` 已实现本任务要求的「服务端每条路由都要有客户端调用方」对账：

- `serverRoutes()`（:74-107）用正则从 `routes.go` 重建完整路径；
- `clientSource()`（:113-151）遍历 `miniapp/src` + `admin/src` 产品源码（排除测试文件）；
- `callerRE()`（:179-194）把路径参数编译成正则、带终止符防 `/redeem` 误匹配 `/redeem/never-called`；
- `TestEveryRouteHasClientCaller`（:203-226）求差集，`KNOWN_UNSERVED` 白名单外的孤儿端点即报错。

实跑结果（本次）：

```
=== RUN   TestEveryRouteHasClientCaller  --- PASS
=== RUN   TestEveryExemptionIsJustified  --- PASS
=== RUN   TestRouteScannerStillFindsRoutes --- PASS
ok  github.com/laiyipao/server/internal/httpapi  0.096s
GUARD_EXIT=0
```

即：**除 6 条白名单端点外，服务端全部 129 条业务路由都有客户端调用方**。"只在客户端（死接口）"= 0（这也与 t424 管理端 61 export↔58 端点全匹配、t426 玩家端 76 export 全有调用点一致）。

## 3. 服务端独有端点逐条判定（白名单 6 条）

`KNOWN_UNSERVED`（route_consumption_test.go:38-50）逐条核对真实消费状态：

| 端点 | 白名单理由 | 本次实证 | 判定 |
|---|---|---|---|
| `POST /api/v1/auth/wechat` | 微信凭证门禁，小程序端已移除 | `docs/projects/laiyipao/01-游戏设计.md:465`、`05-已知限制.md:59`、`06-运维手册.md:11`、`11-API参考.md:15` 均明确「历史接口、非交付目标、未配置回 501」；miniapp 无任何调用 | **有意保留**（有文档锚点） |
| `GET /metrics` | Prometheus 外部抓取器消费，`METRICS_ENABLED` 默认不注册 | `06-运维手册.md:184` 明确默认不挂、采集端可达才开；`laiyipao/docs/ops/laiyipao-c18-readiness.md:14` | **有意保留**（运维端点） |
| `GET /api/v1/admin/reaction-damage-impact` | R18 后端先行，待 admin 接上后删豁免 | **已被调用**：`admin/src/api/index.ts:224` → `DashboardView.vue:285` `fetchReactionDamageImpact()` | **白名单过期**（非真空转） |
| `GET /api/v1/me/reaction-damage-impact` | R19 后端先行，待 miniapp 接上后删豁免 | **已被调用**：`miniapp/src/api/client.ts:1468` → `pages/reactions/reactions.vue:495` | **白名单过期**（非真空转） |
| `GET /api/v1/me/battle-efficiency` | R20 后端先行，待 miniapp 接上后删豁免 | **已被调用**：`client.ts:1445` → `pages/battles/battles.vue:1023` | **白名单过期**（非真空转） |
| `GET /api/v1/admin/battle-efficiency` | R20 后端先行，待 admin 接上后删豁免 | **已被调用**：`admin/src/api/index.ts:257` → `DashboardView.vue:294` `getBattleEfficiency()` | **白名单过期**（非真空转） |

另有探活端点 `GET /healthz`、`GET /readyz` 由守卫 :209-211 直接跳过，属运维探针，文档锚点 `06-运维手册.md:88-89`。

## 4. 缺口判定

- **真空转（服务端有、客户端无任何调用、且非有意保留）：0 条。** 6 条白名单全部有明确处置——2 条有意保留（wechat/metrics，有文档锚点），4 条是"前端已接上但白名单没清"的过期项（恰恰说明端点在被消费，不是真空转）。
- **只在客户端（死接口）：0 条。** 三端并集里客户端每个路径都能在 `routes.go` 找到对应注册。
- **方法不匹配：0 条。** 手工核验脚本报的 6 条"方法不匹配"均为脚本误报：
  - `/events/batch` 服务端 POST，客户端 `utils/telemetry.ts:168` `API_PATH='/events/batch'` 走 POST 上报（脚本把 `request('/events/batch')` 字面的默认 GET 误当调用）；
  - `/mastery` `/me/orders` `/me/rank` `/signin/calendar` `/tasks` 的服务端均 GET，客户端分别由 `client.ts:1113/1557/1263/1183/1145` 以默认 GET 调用——脚本的 method 提取窗口跨越到下一行 `{method:'POST'}` 造成误判。
  - 例证：`client.ts:750` 的 `/wallet` 是纯 GET，脚本却把它列进 SERVER-ONLY（因窗口把别处的 method 串了进来）。
- **路径前缀错位：0 条。** 管理端全部 `/admin/...`、玩家端全部相对 `/api/v1`，无错挂。

## 5. 附产物：白名单过期的卫生建议（不在本任务修复范围）

`route_consumption_test.go:46-49` 的 4 条 R18/R19/R20 豁免理由都写着"待前端接上后必须删除本豁免"。前端现已接上（见 §3 表），这 4 条已过期。保留它们只是让守卫对这 4 个端点"睁一只眼"——它们本身已被消费，不会导致端到端走不通，故不是 S 级缺口，本次不删（删 server 测试白名单超出 t428 边界，且需 captain 确认）。建议后续单独任务清理：删这 4 条后重跑 `TestEveryRouteHasClientCaller` 应仍全绿（端点已有真实调用方）。

## 6. 方法级验证说明（为何不写脚本自动对账）

对 t428 目标 3 的"方法+路径"差集，尝试写过 Python 脚本从三方源码正则提取。但两个固有难点使它不可作为结论依据：

1. 玩家端 `request<T>(path, opts)` 把 method 放在**第二个参数的 opts 对象**里且常跨行，正则窗口会跨越到下一个调用，把 GET 误判成 POST（§4 已列 6 条误报）；
2. admin 的模板串 `` `/admin/levels${qs ? `?${qs}` : ''}` `` 在 `${}` 处截断，产生 `/admin/levels${qs ` 这种伪路径（脚本"CLIENT-ONLY"里 3 条全是此类）。

因此最终以**已有守卫的路径级全绿 + 逐条人工 grep 实证 method** 为结论依据，脚本输出仅作线索、全部逐条复核后推翻。这是刻意的"宁缺毋滥"——不拿不可靠的自动结果凑缺口数。

## 7. 门禁

| 项 | 命令 | 结果 |
|---|---|---|
| 端点消费守卫 | `go test ./internal/httpapi/ -run 'TestEveryRouteHasClientCaller\|TestEveryExemptionIsJustified\|TestRouteScannerStillFindsRoutes' -count=1 -v` | PASS，EXIT=0 |
| 文档完整性 | `node scripts/check-docs-integrity.mjs` | 失效 0、`.tmp-*` 0、规模指标 5 项，EXIT=0 |
| 定向 vitest | N/A（零代码改动） | — |
| git | 未 add/commit/push | — |
