# HTTP 安全响应头与敏感响应缓存策略审计（t990）

- 日期：2026-12-21（工作树取证时间：2026-12-20）
- 范围：`laiyipao/server/internal/httpapi/middleware.go`（修）+ 新测试 + 本 note；oa4rust 只审计未改。

## 1. 取证（file:line）

| 头 | laiyipao | oa4rust |
|---|---|---|
| X-Frame-Options | `middleware.go:788`（DENY） | `shared_http/src/middleware/security.rs:398` 起（含） |
| Content-Security-Policy | `:789`（`default-src 'self'; frame-ancestors 'none'`，**无** unsafe-*） | `security.rs:506`（严格 CSP，enforced） |
| X-Content-Type-Options | `:791`（nosniff） | 有（`:1216` 的测试断言） |
| Referrer-Policy | `:793`（no-referrer） | 有 |
| Cache-Control | **改前无**（本单新增） | `security.rs:500`（no-store） |
| Strict-Transport-Security | **改前无**（本单新增，仅生产） | 有（非 dev 时） |
| Permissions-Policy | **改前无**（本单新增） | 未在本次取证中看到（留待后续） |
| CORS | `:711-748`：dev 下 `*`；prod 默认不发头，配了白名单才回显具体 origin；**全仓零 cookie、不设 Allow-Credentials** | n/a |

## 2. 判定表

| 判据 | laiyipao 改前 | 判定与处置 |
|---|---|---|
| 敏感响应缺 `Cache-Control: no-store` | 缺 | **已修**：`/api/**` 一律 `no-store`，唯一例外 `/api/v1/config`（它靠 ETag/304 省流量，设了反而废掉 304） |
| 缺 nosniff / frame options | 不缺（:788/:791） | 无改动 |
| CSP 缺失或过宽（unsafe-inline） | 不缺且不过宽（:789） | 无改动 |
| HSTS 缺失 / includeSubDomains 风险 | 缺 | **已修**：仅生产下发 `max-age=31536000`，**不带** includeSubDomains（本服务不拥有整个父域）；dev 不发（否则 localhost 被升 https） |
| CORS `*` 与 credentials 并用 | 不并用（无 Allow-Credentials；`*` 仅 dev） | 无改动 |

oa4rust 侧：CSP/nosniff/frame/no-store 已在 `security.rs` 有实现，本单只审计，未改。

## 3. 测试与注入

新文件 `internal/httpapi/security_headers_test.go`（3 条，全过）：
- 基线：frame DENY、nosniff、no-referrer、no-store、HSTS（生产），CSP 含 frame-ancestors 且不含 unsafe-*，HSTS 不含 includeSubDomains，Permissions-Policy 非空；
- `/api/v1/config` 不 no-store；
- dev 不发 HSTS，但基线头与 no-store 仍在。

**注入反证**：删掉 `c.Set("Cache-Control", "no-store")` →
```
--- FAIL: TestSecurityHeadersBaseline
    security_headers_test.go:58: Cache-Control = ""，期望 "no-store"
```
文件 SHA256 还原一致（restore=True），复跑 ok。

## 4. 门禁

| 命令 | 退出码 | 说明 |
|---|---|---|
| `gofmt -l internal` | 空 | 无未格式化文件 |
| `go vet ./...` | 0 | |
| `go test ./... -p 1 -count=1`（一次性 PG16 + 迁移 + seed） | **1** | 唯一失败：`cmd/api` 的 `TestRunReportsBootstrapAdminFailure` —— 既有且与本单无关（此前 t519 也见过）；httpapi 包全绿 |
| `node scripts/check-docs-integrity.mjs` | 0 | |

## 5. 类别与风险

- 本单属 **S**（一个中间件 + 3 条测试），风险低：新增头都是标准值，唯一例外是 `/api/v1/config` 的缓存例外（已用测试钉住）。
- 待后续：Permissions-Policy 在 oa4rust 侧是否需要；HSTS preload 不在本单范围。
