# 错误响应一致性审计：同一失败语义的 code / HTTP 状态（t608）

- 日期：2026-12-20
- 范围：`oa4rust/backend/crates/*/src`（排除测试与生成文件）+ 前端错误消费口径
- 结论：**差异存在但均可归类**；**没有发现「前端/SDK 会静默走错分支」的真缺陷 → 零代码改动**（本 note 之外未写仓库）。

## 1. 方法

脚本按失败语义关键词（不存在/not found、无权限/forbidden、未登录/unauthorized、参数/invalid）给每行归类，并记录它是哪种表达：

- `200 + ActionResult::error(...)`（legacy Java 契约形状）；
- `AppError::NotFound` → 404、`Forbidden` → 403、`Unauthorized` → 401、`BadRequest` → 400、`Internal` → 500（`shared_db/src/error.rs` 的 `into_response` 映射）。

## 2. 差异表（实测计数）

| 失败语义 | 表达方式与计数 | 代表证据 |
|---|---|---|
| **不存在** | `200+error` **811**；`AppError::NotFound`(404) **189**；`BadRequest`(400) **12**；`Forbidden`(403) **2**；`Internal`(500) **1** | attendance/src/lib.rs:546（200+error）；attendance_assemble_control:5383（404）；auth/sso.rs:135（400）；processplatform_assemble_surface/attachment.rs:170（403，刻意不泄露存在性）；auth/captcha.rs:61（500） |
| **无权限** | `AppError::Forbidden`(403) **423**；`200+error` **11** | attendance/src/lib.rs:523（403）；auth/check_token.rs:38、calendar u2.rs:825（200+error） |
| **未登录** | `AppError::Unauthorized`(401) **352**（无 200+error） | attendance/src/lib.rs:77 等 |
| **参数错误** | `BadRequest`(400) **28**；`200+error` **16** | auth/andfx.rs:128（400）；auth/captcha.rs:88（200+error） |

## 3. 判定（逐类）

| 差异 | 判定 | 理由 |
|---|---|---|
| 不存在：200+error vs 404 | **风格差异，不改** | SDK 的错误分支按键是**信封 `type`** 而不是 HTTP 状态：`envelopeGuard.ts` 的 `envelopeFailure()` 只在 `type === 'error'` 时抛错；`packages/core` 对非 2xx 也统一抛 `ApiError`（`transport.ts:45-56`）。两种形状都会成为「错误」，不会把 404 当成功。 |
| 无权限：403 vs 401 | **有意差异，白名单** | 401 = 网关/会话层（未登录、会话过期，`Unauthorized`）；403 = 业务权限（已登录但无权限，`Forbidden`）。前端分别映射 `AuthenticationError` 与 `PermissionError`（`packages/core/src/errors.ts`）。 |
| 不存在：400 / 403 / 500 | **记录，不改**（400/500）；**白名单**（403） | 400（12 处）是历史 handler 的宽松用法，仍是 4xx 错误；500（auth/captcha.rs:61）在**生成**验证码失败的上下文里是真正的服务端错误（该 match 两支都返回 Internal，属死区分，风格问题）；403（attachment.rs:170/1225）是刻意「不泄露存在性」。 |
| 参数错误：400 vs 200+error | **风格差异，不改** | 同第一行：两者都是错误，`BadRequest` 还带结构化 400。 |

## 4. 有意差异白名单（含理由）

1. **401 vs 403**：网关/会话 401 vs 业务权限 403（前端分别走 `AuthenticationError` 与 `PermissionError`）。
2. **404 vs 200+error**：新栈（AppError）与 Java parity 契约（ActionResult::error）并存；前端两种都按错误处理。
3. **不存在 → 403**：`U2Gate::NotFound | Forbidden => Forbidden`（attendance 附件等），刻意不区分存在性。

## 5. 未能证明为缺陷的项（如实）

- 「不存在」有 400/500 两种杂散表达，但都仍是错误响应；要找的是「被当成成功」的路径，本审计没有找到这样的消费方。
- 前端里直接看 HTTP `response.ok` 的地方（如文件下载）只针对二进制下载，不涉及本表语义。

## 6. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check --workspace --all-targets` | 见任务回报 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 见任务回报 |
| `cargo +1.100.1 fmt --check` | 见任务回报 |
| `node scripts/check-docs-integrity.mjs` | 见任务回报 |

无代码改动，未起带库 PG。未碰 `.local.keys`，未 git add/commit/push。
