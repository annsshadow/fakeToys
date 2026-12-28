# 03 · 关键数据结构与接口说明

---

## 文档口径（2026-12-22，HEAD `24e0da31f`）

> 本册以当前分支 HEAD 代码为事实来源：结构与签名以 `oa4rust/backend/crates/{shared,shared_db,shared_http}/src` 与各 crate 源码为准，业务 API 全量以 `/openapi.json` 为准。

| 项 | 现量 | 依据 |
|---|---|---|
| crate 与脚本 | `crates/` 下 75 个 crate；`create_app()` 内 65 处 Router `.merge()`；`migrations/` 247 个顶层 `.sql`（131 正向 + 116 回滚，最大正向 `129_backfill_calendar_createor_not_null.sql`） | 目录实测、`oa4rust/backend/src/lib.rs` |
| API 文档路由 | `/swagger-ui` 已挂载，用 `SwaggerUi::new("/swagger-ui").config(Config::new(["/openapi.json"]))` 指向带缓存的 `/openapi.json` | `oa4rust/backend/src/main.rs:46-58` |

## 1. 统一响应信封 `ActionResult<T>`

定义：`oa4rust/backend/crates/shared_http/src/response.rs`（经 `shared::response` 转发）。**所有 API 响应的统一 JSON 结构**，`None` 字段跳过序列化：

```jsonc
// 成功（非分页，ActionResponse::success）
{
  "data": { /* 业务数据 */ },
  "type": "success",
  "message": "",            // 成功时为空串
  "date": "2026-10-14 12:00:00",  // 服务器时间 yyyy-MM-dd HH:mm:ss
  "spent": 0,               // 耗时 ms（此处恒 0；精确耗时尚未实现）
  "size": 0,
  "count": 0,
  "position": 0
}
// 分页端点使用分页信封填真实计数（count/size）；非分页传 (0, -1)

// 错误：无 data 字段；prompt 承载异常类名风格字符串
{
  "type": "error",
  "message": "具体错误描述",
  "date": "2026-10-14 12:00:00",
  "spent": 0, "size": -1, "count": 0, "position": 0,
  "prompt": "ExceptionEntityNotExist"
}
```

**前端判定规则**：以 `type` 字段区分成功/错误（`"success"` / `"error"`），不要依赖 HTTP 状态码以外字段做分支。

## 2. 错误类型 `AppError`

定义：`shared_db/src/error.rs`，实现 `IntoResponse`（5xx 写带 trace_id 日志）：

| 变体 | 语义 | 典型 HTTP |
| --- | --- | --- |
| `Database(sqlx::Error)` | 数据库错误 | 500 |
| `InternalAnyhow` / `Internal(String)` / `InternalWithSource` | 内部错误（含带原因链/带消息） | 500 |
| `BadRequest(String)` | 请求参数错误 | 400 |
| `Unauthorized` | 未认证 | 401 |
| `NotFound` | 资源不存在 | 404 |
| `Forbidden` | 无权限（RBAC/CSRF） | 403 |
| `NotImplemented` | 未实现 | 501 |
| `Unavailable` | 依赖不可用 | 503 |
| `MissingConfig` | 配置缺失 | 500 |

## 3. 认证会话模型

- **形态**：HttpOnly Cookie 会话（浏览器安全基线）。会话体由 `SessionManager` 管理：**单实例内存会话 + PostgreSQL 持久化**（`shared_http/src/session.rs`，2026-10-28 单实例决策，已移除 Redis 依赖，无跨实例缓存/吊销通道）。
- **配置**（`shared_http/src/config.rs` `AuthConfig::from_env()`，`DEFAULT_SESSION_TTL_SECONDS = 7200`）：
  - `APP_PUBLIC_ORIGIN`：浏览器请求 API 的公开源，**必须与实际访问 origin 一致**，否则 CSRF 层以 403 拒绝写请求；
  - `AUTH_COOKIE_SECURE`：生产必须 `true`（HTTPS）；
  - `SESSION_TTL_SECONDS`：会话 TTL（默认 7200）；
  - `RUST_ENV=production` 时上述项显式必填。

### 核心 auth API（`crates/auth/src/lib.rs`，节选）

> 下表为后端根路径（直连 `:3000`）；桌面端 `ApiClient` 在 `main.ts` 里 `setBase('/oa4rust-api')`，由 Vite/nginx 去掉该前缀后转发；移动端 `mapi` 直接请求根路径。

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| POST | `/authentication` 或 `/authentication/login` | 登录（限流精确命中这两个路径） |
| DELETE | `/authentication`；POST `/authentication/logout` | 登出 / 安全登出 |
| GET | `/authentication` 或 `/authentication/who` | 当前用户（whoami） |
| POST | `/authentication/refresh` | 会话刷新（前端 401 自动重试依赖它） |
| POST | `/authentication/code` | 验证码 |
| POST | `/authentication/sso`；`/sso/encrypt` | SSO 登录 / 加密票据 |
| GET | `/authentication/oauth/list` | OAuth 提供方列表 |
| GET | `/authentication/unit/list` / `role/list` / `group/list` | 单位/角色/群组列表 |

另有 oauth / oidc / ldap / mpweixin / qiyeweixin / welink / zhengwudingding / sms / two_factor / switch_user / bind 等族路由（`crates/auth/src/` 各同族模块）。

### 中间件豁免与限流目标（`shared_http/src/middleware/constants.rs`）

- `AUTH_EXEMPT_PATHS` / `AUTH_EXEMPT_PREFIXES`：无需会话即可访问的路径（登录、验证码、`/health` 等）。
- `AUTH_RATE_LIMIT_EXACT = ["/authentication", "/authentication/login"]` + `AUTH_RATE_LIMIT_PREFIXES`：认证类端点单独限流；`RATE_LIMIT_WINDOW_MINUTES = 1`。
- `SECRET_INIT_PATHS = ["/secret/check", "/secret/set", "/secret/set/cancel"]`。
- `ADMIN_WRITE_PREFIXES` / `ADMIN_WRITE_DEPRECATED_PREFIXES`：管理写族门禁（越权收口模式，见审计文档）。

## 4. 路由与端点总览

| 端点 | 说明 |
| --- | --- |
| `GET /health` | 健康检查，返回 `"ok"`（`shared_http/src/router.rs`，无认证） |
| `GET /openapi.json` | utoipa `ApiDoc` 全量 OpenAPI JSON（`main.rs` 挂载） |
| `/ws/realtime` | WebSocket 实时协议入口（`realtime::ws_route()`） |
| `/ws/realtime/room/{room_id}` | 房间通道 |
| `/ws/realtime/room/{room_id}/stats` | 房间统计 |
| `POST /mcp` | MCP JSON-RPC（仅 `--http` 启动参数时挂载，复用会话认证；`main.rs::mcp_app` 透传 `Authorization` 头给 `ToolBridge` 并套用与主路由同口径的 panic/超时/body 防护） |
| `/*`（其余） | SPA 静态托管：命中静态文件原样返回，未命中回 `index.html`；`/api/**`、`/ws/**` 未知路径保持 404 |

业务 API 全量清单：以 `/openapi.json` 与 `oa4rust/tests/contracts/` 下的路由 fixture 为准。

## 5. 核心横切接口（`shared_db` / `shared_http`，`shared` 为转发 facade）

| 接口 | 签名要点 | 用途 |
| --- | --- | --- |
| `create_pool()` | `shared_db::db::create_pool() -> Pool`（deadpool-postgres） | 建连接池，读 `DATABASE_URL` |
| `run_migrations(&Pool)` | `shared_db::migrate.rs`；`-> MigrationReport { applied, skipped }` | 幂等执行 `migrations/`（忽略 `*_rollback.sql` 与 `archive/`，按文件名序） |
| `SessionManager` | `shared_http::session.rs`；`with_pool_and_config(pool, auth_config)` | 会话存取（内存 + PG 持久化） |
| `RateLimiter` | `shared_http::rate_limit.rs`；`new()` | 进程内滑动窗口限流（按客户端 IP） |
| `SqlDialect`（trait） | `quote_ident / param / json_type / cast_text / ilike_op / format_sql` … | PG/MySQL 方言切换（`shared_db/src/db/dialect.rs`） |
| `rewrite_pg_to_mysql` | `shared_db/src/db/rewriter.rs` | PG SQL → MySQL 兼容改写 |
| `BlobStorage`（trait） | 实现：`FsBlobStorage` / `PgBlobStorage` / `DbBlobStorage`；`storage_with_pool(pool)`（按 `STORAGE_BACKEND=fs|db`）、`storage_from_env()` | 文件二进制存储抽象 |
| `CrudSpec` + `crud_create/save/delete` | `shared_http/src/crud.rs` | 通用真实化 CRUD handler 生成 |
| `row_to_json(&Row)` | `shared_http/src/response.rs` | 未知列通用行转 JSON（核心标量类型；时间等复杂类型建议 handler 显式映射） |
| `PermissionLevel / PermissionRegistry` | `shared_http/src/middleware/rbac.rs` | RBAC 授权模型（authorize 中间件使用） |

## 6. WebSocket 实时协议（`realtime` crate）

- `RealtimeMessage`：消息体结构；`RealtimeManager`：房间/连接管理（自带 state，不依赖 pool）。
- 端点见上表；`/ws/**` 未知路径 404，不回退 HTML。
- 前端对应：桌面 `@oa4rust/sdk` 的 `websocket.ts`；移动端 H5 走同一协议。

## 7. MCP 工具接口（`mcp_server` crate）

- 传输：HTTP `POST /mcp`，JSON-RPC 2.0；启动需 `--http` 标志。
- 方法：`initialize`（协议版本 `2024-11-05`）、`tools/list`、`tools/call`；未知 method 返回 `-32601`。
- 鉴权：透传调用方 `Authorization` 头，复用现有会话认证，无重复逻辑（`main.rs::mcp_app`）。
- 工具桥：`tool_bridge::ToolBridge`——把后端已注册业务路由封装为 MCP 工具（清单见 `generated_routes.rs`，可用 `backend/scripts/gen_mcp_tools.py` 生成）。

## 8. 数据库 schema 脚本约定

- 目录：`oa4rust/backend/migrations/`（247 个顶层 `.sql` 文件，其中 131 正向 + 116 `*_rollback.sql`；历史归档在 `archive/`）。
- 命名：正向 `NNN_description.sql`；回滚 `NNN_description_rollback.sql`（启动时**忽略**）；历史归档 `archive/`（忽略）。
- 执行：启动自动幂等执行（`run_migrations`），无需手工 SQL；`--migrate-only` 仅执行脚本后退出（CI/部署流水线用）；`--rollback-to <version>` 默认 dry-run，加 `--apply` 才执行回滚（`backend/src/main.rs`）。
- **成对约定**：新增正向脚本应同时提供 `*_rollback.sql`；除 15 个早期脚本（001/002/005/006×2/007×3/008/015/016/021/038/049/107）外均成对，未核实其余历史脚本缺失原因。

## 9. 前端契约类型（TypeScript）

- 核心类型源：`frontend/packages/core/src/types.ts`（`OAUser`、`OrgGroup`、`PagedResponse`、`ApiResponse` 等）；`@oa4rust/sdk` 主入口只导出框架无关部分、Vue 绑定走 `@oa4rust/sdk/vue`，并保留 `@oa4rust/sdk/core` 兼容层转发 `@oa4rust/core`。
- 消费规则：**移动端只 `import type`**（编译期擦除，不引运行时）；桌面端正常引运行时。
- 契约守卫：`oa4rust/tests/contracts/schema.test.ts` + `schemas.json` / `fixtures.json` 校验形状一致；当前 HEAD 无 `production-serialization.test.ts`（早期文档曾引用，已移除）。
