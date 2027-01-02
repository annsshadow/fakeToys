# 03 · 关键数据结构与接口说明

## 文档口径（2027-01-03，基线 `cfa7cd65a`）

> 结构与签名以 `oa4rust/backend/crates/{shared,shared_db,shared_http,realtime,mcp_server}` 及各 crate 路由源码为准；业务 API 全量以运行时 `/openapi.json` 为准。本轮为静态核对。

| 项 | 现量 | 依据 |
|---|---|---|
| crate / 脚本 | 75 个 workspace crate；`migrations/` 顶层 249 个 `.sql`（132 正向 + 117 回滚，最大正向 `130_general_approval.sql`） | `backend/Cargo.toml`、`backend/migrations/` |
| 路由合并 | `create_app()` 内 65 处 `.merge()`；根 crate `facade.rs` 另挂 4 条只读 `/api/v2/*` | `backend/src/lib.rs`、`backend/src/facade.rs` |
| OpenAPI | `/openapi.json` 由 `openapi::ApiDoc` 启动后首次请求生成并 `OnceLock` 缓存；生成物头标注 **3260 path items / 29 tags** | `backend/src/main.rs:28-58`、`crates/openapi/src/lib.rs` |
| Swagger UI | `SwaggerUi::new("/swagger-ui").config(Config::new(["/openapi.json"]))` | `backend/src/main.rs:54-59` |

## 1. 统一响应信封 `ActionResult<T>`

定义：`oa4rust/backend/crates/shared_http/src/response.rs`（经 `shared::response` 转发）。所有业务 API 的统一 JSON 形状；`None` 字段跳过序列化。

```jsonc
// 成功：ActionResult::success(data)
{
  "data": { /* 业务数据 */ },
  "type": "success",
  "message": "",                      // 成功时为空串
  "date": "2026-10-14 12:00:00",      // 服务器本地时间 yyyy-MM-dd HH:mm:ss
  "spent": 0,                         // 恒 0（既定契约；精确耗时尚未实现）
  "size": 0, "count": 0, "position": 0
}
// 分页端点用 ActionResult::legacy_success(data, count, size) 填真实计数；
// 非分页常按既有契约传 (count=0, size=0) 或 (0, -1)，以各 handler 为准。

// 错误：ActionResult::error(message) —— 无 data 字段，prompt 承载异常类名风格字符串
{
  "type": "error",
  "message": "具体错误描述",
  "date": "2026-10-14 12:00:00",
  "spent": 0, "size": -1, "count": 0, "position": 0,
  "prompt": "ExceptionEntityNotExist"
}
```

- `error_response(status, message)` 工厂按 HTTP 状态挑 `prompt`：401 → `ExceptionUnauthorized`，404 → `ExceptionEntityNotExist`，其余 → `ExceptionInternal`；`size=-1`。
- 前端以 `type` 区分 `"success"` / `"error"`；`spent` 恒 0 属契约（见 [09-维护.md](09-维护.md) 风险登记），handler 不应私造元数据。
- `row_to_json(&Row)` 支持 BOOL、INT2/4/8、FLOAT4/8、TEXT/VARCHAR/NAME/BPCHAR、JSON/JSONB、UUID、TIMESTAMP/TIMESTAMPTZ/DATE/TIME；NULL 与未知类型列**省略键**；`NUMERIC` 仍是残留（调用侧显式 `::float8`/`::text`）。
- 分页上限：`MAX_PAGE_SIZE = 200`、`MAX_PAGE_NUMBER = 10_000`、`MAX_PAGE_OFFSET = 1_999_800`；`page_size` / `page_offset` / `page_window` 做校验，超限返回 400 而非静默截断。

## 2. 错误类型 `AppError`

定义：`shared_db/src/error.rs`，实现 `IntoResponse`（5xx 写带 trace 日志）；SeaORM 错误由 `shared_db::db::classify_orm_error` 归类。

| 变体 | 语义 | 典型 HTTP |
| --- | --- | --- |
| `Database(sqlx::Error)` | 数据库错误（sqlx/SeaORM 路径） | 500（可重试类由分类器映射为 503） |
| `InternalAnyhow(anyhow::Error)` / `Internal` / `InternalWithSource { context, cause }` | 内部错误；后者带位置与原因链但对外只回固定 `internal server error` | 500 |
| `BadRequest(String)` | 请求参数错误 | 400 |
| `Unauthorized` | 未认证 | 401 |
| `NotFound` | 资源不存在 | 404 |
| `Forbidden` | 无权限（RBAC/CSRF/门禁） | 403 |
| `NotImplemented` | 未实现 | 501 |
| `Unavailable(String)` | 依赖暂不可用（连接池超时/DB IO 等） | 503 |
| `MissingConfig { item, context }` | 外部连接器/服务缺少必要配置（`item` 指明缺哪项） | 503 |

辅助：`AppError::internal_with_source(context, source)`；`map_err` 不得用 `|_|` 丢弃 source。deadpool/tokio-postgres 查询错误走 `classify_query_error`。

## 3. 认证与会话模型

- **会话载体**：HttpOnly Cookie，名为 `oa4rust_session`（`shared_http/src/middleware/token.rs`）。`extract_authentication` **Cookie 优先**；无 Cookie 时才读 `Authorization: Bearer <token>`；Cookie 存在但空/无效时不回退 Bearer。
- **CSRF**：仅当请求是 `POST/PUT/PATCH/DELETE` 且认证方式为 Cookie 时要求 `Origin` 等于 `AuthConfig.public_origin`（允许 `localhost` ⇄ `127.0.0.1` 的同端口回环镜像）；Bearer 或无会话请求不经过该分支。Origin 不匹配 → `AppError::Forbidden`（403）。
- **存储**：`SessionManager` 单实例内存 `HashMap<String, Session>` + PostgreSQL 持久化（`pool: Option<Pool>`）；支持可选 `hmac_secret`；无效 token 负缓存 TTL 5 秒 / 容量 1024；人员禁用状态缓存 TTL 30 秒（禁用后不再放行在途会话）。无 Redis。
- **配置 `AuthConfig::from_env()`**（`shared_http/src/config.rs`）：`RUST_ENV` 去空白转小写后为 `production` 或 `prod` 即生产模式。生产模式必须显式提供 `APP_PUBLIC_ORIGIN`（且为 https、仅 scheme+host+port）、`AUTH_COOKIE_SECURE=true`、`SESSION_TTL_SECONDS`；非生产缺省为 `http://localhost:3000`、`false`、`7200`。`SESSION_TTL_SECONDS` 允许 1..=i64::MAX。启动失败上下文 `invalid browser authentication configuration`。
- **多通道登录**：SSO、OAuth、OIDC、LDAP、企业微信、微信小程序、welink、政务钉钉、短信、双因素、切换用户、AndFx 等；`AUTH_LEGACY_COMPAT=true` 时兼容旧 MD5/DES 口令与 3DES SSO 令牌并打 warn。

### 3.1 认证路由（`crates/auth/src/lib.rs` 实测：28 条直接 `.route(` + 8 个合并子 router）

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| POST | `/authentication`、`/authentication/login` | 密码登录（限流精确命中二者） |
| DELETE | `/authentication` | 登出 |
| POST | `/authentication/logout`、`/authentication/safe/logout` | 登出 / 安全登出 |
| GET | `/authentication`、`/authentication/who` | 当前用户 whoami |
| POST | `/authentication/refresh` | 会话续期（前端 401 自动重试依赖） |
| POST | `/authentication/code`；GET `/authentication/code/credential/{credential}` | 验证码校验 / 发送 |
| GET | `/authentication/unit/list`、`/authentication/role/list`、`/authentication/group/list` | 单位 / 角色 / 群组列表 |
| GET | `/authentication/oauth/list`、`/authentication/oauth/qywx/config`、`/authentication/oauth/dingding/config`、`/authentication/oauth/name/{name}` | OAuth 配置与列表 |
| GET | `/authentication/oauth/login/qywx/code/{code}`、`/authentication/oauth/login/dingding/code/{code}`、`/authentication/oauth/login/name/{name}/code/{code}/redirecturi/{redirectUri}`、`/authentication/oauth/bind/name/{name}/code/{code}/redirecturi/{redirectUri}` | OAuth 登录/绑定回调 |
| POST | `/authentication/two_factor` | 双因素登录 |
| POST | `/authentication/check/token` | token 校验 |
| POST | `/authentication/sso`、`/authentication/sso/encrypt`；GET `/authentication/sso/client/{client}/token/{token}` | SSO 登录 / 加密票据 / 客户端令牌登录（注意均在 `/authentication` 前缀下） |
| POST | `/authentication/switchuser` | 切换用户 |
| GET | `/andfx/moa/sso/token/{token}/enter/{enterId}` | AndFx MOA SSO |

另由 `auth::router` `.merge()` 的子 router：`oidc::oidc_router`、`captcha::captcha_router`、`sms::sms_router`、`bind::bind_router`、`welink::router`、`mpweixin::router`、`qiyeweixin::router`、`zhengwudingding::router`（具体路径以运行时 `/openapi.json` 或各模块源码为准）。

### 3.2 中间件常量（`shared_http/src/middleware/constants.rs`）

- `AUTH_EXEMPT_PATHS` / `AUTH_EXEMPT_PREFIXES` / `AUTH_EXEMPT_BLOCKED_PATHS`：认证豁免清单与黑名单；包含 `/health`、认证登录/登出/who、验证码、OAuth 回调、刷新、SSO 注册/重置等。豁免与 `PermissionRegistry` 的 Public 判定需双锁一致，否则 fail-closed（`auth_middleware` 注释）。
- `SECRET_INIT_PATHS = ["/secret/check", "/secret/set", "/secret/set/cancel"]`：仅系统未初始化（`auth_person` 无未锁定未删除记录）窗口允许匿名；查询失败 fail-closed。
- `AUTH_RATE_LIMIT_EXACT`：`/authentication`、`/authentication/login`、`/person/regist`、`/organization/assemble/personal/regist`、`/organization/assemble/authentication/authentication`、`/secret/captcha/verify`。
- `AUTH_RATE_LIMIT_PREFIXES`：`/authentication/code`、`/authentication/two`、`/authentication/safe`、`/authentication/switchuser`、`/person/regist/code`、组织认证/注册/重置别名、`/reset`、`/secret/check`、`/secret/set`、`/secret/cancel`、`/express/person|unit|identity|group|role` 等。
- `RATE_LIMIT_WINDOW_MINUTES = 1`；`ADMIN_WRITE_PREFIXES` / `ADMIN_WRITE_DEPRECATED_PREFIXES` 为管理写族门禁。
- 请求防护：`DEFAULT_REQUEST_TIMEOUT_SECONDS = 30`（`REQUEST_TIMEOUT_SECONDS=0` 关闭）、`DEFAULT_REQUEST_BODY_LIMIT_BYTES = 2 MiB`（`REQUEST_BODY_LIMIT_BYTES`）、`DEFAULT_SLOW_REQUEST_MS = 1000`（`SLOW_REQUEST_MS`）。

## 4. 路由与端点总览

| 端点 | 说明 |
| --- | --- |
| `GET /health` | 健康检查（`shared_http/src/router.rs`，匿名豁免） |
| `GET /openapi.json` | `ApiDoc::openapi().to_json()` 的 OnceLock 缓存文本 |
| `GET /swagger-ui`、`/swagger-ui/`、`/swagger-ui/{*rest}` | Swagger UI 静态页；初始化指向 `/openapi.json` |
| `GET /api/v2/workbench/todos?page=&size=` | 只读门面：复用 `processplatform_assemble_surface::task_list_my_paging_page_size_size` |
| `GET /api/v2/org/directory` | 只读门面：复用 `auth::unit_list` |
| `GET /api/v2/content/reviews` | 只读门面：复用 `cms_assemble_control::document_filter_paging_u3` |
| `GET /api/v2/audit/logs` | 只读门面：复用 `cms_assemble_control::log_list` |
| `GET /ws/realtime` | WebSocket 全局默认房间入口（需会话，否则 401） |
| `GET /ws/realtime/room/{room_id}` | 房间通道；先 `can_access_room`，无权 403 |
| `GET /ws/realtime/room/{room_id}/stats` | 返回 `{"room","connections","type":"success"}` |
| `POST /mcp` | MCP JSON-RPC 2.0；仅 `--http` 启动时挂载，需会话 |
| 其余 GET/HEAD | 静态文件（`/assets/*` immutable 长缓存）或 SPA 回退 `index.html` |
| 未知 `/api/**`、`/ws/**`、`/oa4rust-api/**`、`/oa4rust-ws/**`、`/mcp/**`（大小写归一）及任何非 GET/HEAD 未命中 | 404，不回 HTML |

- SPA fallback 兼容带 `/oa4rust` 与去前缀路径；路径段含 `..` 返回 403；`index.html` 用 mtime 判失效的内存缓存。
- 业务 API 全量以 `/openapi.json` 与 `oa4rust/tests/contracts/` 下路由 fixture 为准；历史台账（如 endpoint inventory 13.8% 平均 DB 率、2645 handler 等）不是当前真值。

## 5. 核心横切接口（`shared_db` / `shared_http`，经 `shared` facade 转发）

| 接口 | 签名 / 入口要点 | 用途 |
| --- | --- | --- |
| `create_pool()` | `shared_db::db::create_pool() -> Result<Pool, DbError>`（deadpool-postgres） | 主连接池；读 `DATABASE_URL` 与 `DB_*` 调优 |
| `create_sea_orm_pool()` | `shared_db::db::create_sea_orm_pool() -> Result<DatabaseConnection, DbError>` | SeaORM 连接（同库、同 TLS/statement_timeout/timezone 约定） |
| `run_migrations(&Pool)` | `-> anyhow::Result<MigrationReport>`；`MigrationReport { applied: Vec<String>, skipped: Vec<String> }` | 幂等执行正向迁移 |
| `rollback_migrations(&Pool, target, apply)` | `-> anyhow::Result<RollbackReport>`；`RollbackPlan { keep, entries }`、`RollbackReport { dry_run, keep, planned, rolled_back }` | dry-run / 执行回滚 |
| `SessionManager` | `with_pool_and_config(pool, auth_config)` 等 | 会话签发、校验、吊销、按人清理、过期清理 |
| `RateLimiter` | `new()`；`check_rate_limit(key, max, window_minutes)`、`record_failure`、`reset`、`cleanup` | 进程内滑动窗口限流 |
| `SqlDialect`（trait） | `PostgresDialect` / `MySQLDialect`：引号、占位符、类型转换、ILIKE 等 | 方言切换（`shared_db/src/db/dialect.rs`） |
| `rewrite_pg_to_mysql` | `shared_db/src/db/rewriter.rs` | PG SQL → MySQL 兼容改写 |
| `BlobStorage`（trait） | `put/get/delete`；`FsBlobStorage` / `PgBlobStorage` / `DbBlobStorage`；`storage_with_pool(pool)`、`storage_from_env()` | 文件二进制存储抽象（见 04） |
| `CrudSpec` + `crud_create/save/delete`（及 `*_owned`） | `shared_http/src/crud.rs` | 通用 CRUD handler 构造 |
| `row_to_json(&Row)` | `shared_http/src/response.rs` | 行转 JSON（类型见 §1） |
| `PermissionLevel` / `PermissionRegistry` / `authorize_middleware` | `shared_http/src/middleware/rbac.rs` | RBAC 授权 |
| `AuthConfig::from_env()` | `shared_http/src/config.rs` | 认证配置与生产闸门 |

## 6. WebSocket 实时协议（`crates/realtime/src/lib.rs`）

- **消息结构 `RealtimeMessage`**：`room: String`、`sender: String`、`content: String`、`msg_type: String`（序列化键为 `type`）、`timestamp: i64`（毫秒 Unix 时间）、`data: serde_json::Value`（缺省 Null）。构造函数 `RealtimeMessage::new(room, sender, content, msg_type)`；`to_json()`。
- **管理器 `RealtimeManager`**（`Arc<Mutex<HashMap<String, RoomHandle>>>`，每个房间 `broadcast::channel(1024)`）：`join(room_id, conn_id) -> Receiver`、`leave`、`broadcast`、`broadcast_im -> 在线连接数`、`register_sender`（roster；同身份可多连接）等。不依赖数据库连接池存状态。
- **上行解析 `parse_uplink(room, sender, text) -> Uplink`**：
  - `Uplink::Im(RealtimeMessage)`：`type` 为 `im_create`/`im_revoke`/`im_conversation`/`notification`/`process_task`，或 `message`（`{type:"message", channel, data}` → 归一为 `im_create`，room=channel）；
  - `Uplink::JoinRoom(room_id)` / `Uplink::LeaveRoom` / `Uplink::Presence(sender)`（身份只取服务端会话，忽略客户端自称）；
  - `Uplink::Ignore`：`ping`、未知类型、非对象、非法 JSON（不广播，避免心跳污染房间）。
- 旧辅助 `client_message` 只接受上述 5 类 IM 事件且 `data` 必须为对象，否则 `RealtimeError::InvalidEnvelope`。
- **鉴权**：`ws_handler`/`ws_room_handler` 要求 `Extension<Session>`（由全局 auth 中间件识别 Cookie/Bearer），否则 401；房间入口另经 `can_access_room(pool, room_id, person_unique)`，失败 403。
- 前端对应：`@oa4rust/core` 的 `websocket.ts` / `websocketLifecycle.ts`（经 `@oa4rust/sdk` 透出），按 `{type,data,timestamp}` 事件分发；`@oa4rust/sdk` 导出 `setWebSocketBase`，桌面入口注入 `/oa4rust-ws`。

## 7. MCP 工具接口（`crates/mcp_server`）

- **传输**：主二进制仅在 `--http` 时把 `mcp_app`（只注册 `POST /mcp`）merge 到主 axum 应用；独立 `mcp_server/src/main.rs` 另可运行 stdio/HTTP（`run_stdio`），并支持 `X-API-Key`（`MCP_API_KEY`）门禁。
- **主二进制 `/mcp` 安全层**（`src/main.rs` 的 `mcp_app`/`apply_mcp_auth_layers`/`apply_mcp_request_guards`）：`authorize → auth → csrf → rate_limit` + `security_headers` + `trace`，再套 `panic_guard`（内）→ 超时 → body 上限（外）。handler 要求 `Extension<Session>`。
- **启动闸门**：`--http` 时 `validate_bind_security(&bind_addr, MCP_API_KEY)`：绑定非回环（只认 `127.0.0.1`、`localhost`、`::1`）且未配置非空 `MCP_API_KEY` 则硬失败退出。不带 `--http` 的主服务不受此闸门影响。
- **JSON-RPC 方法**：`initialize` → `{"protocolVersion":"2024-11-05","capabilities":{"tools":{"listChanged":false}},"serverInfo":{"name":"oa4rust-mcp","version":"0.1.0"}}`；`tools/list` → `ToolBridge::list_tools()`；`tools/call` → 解析 `ToolCallParams{name, arguments}`（失败 `-32600 invalid params: ...`）→ `call_tool_with_session(params, Some(session))`；未知 method → `-32601 method not found: ...`。成功/错误包装为 `JsonRpcResponse::ok/err`。
- **`ToolBridge::new(pool, session_manager)`**：在内部构建与主应用同口径的 router；`call_tool_with_session` 把 path 参数替换/编码、非 path 参数对 GET 转 query、对其余转 JSON body，并携带调用方 Session，使每条工具路由沿用与 HTTP 相同的鉴权/RBAC。未知工具返回 `McpError::invalid_request("unknown tool: ...")`。
- **工具面收敛**：内部注册表为手写 `ROUTE_DEFS` + `GENERATED_ROUTE_DEFS`（`generated_routes.rs` 由 `scripts/gen_mcp_tools.py` 生成，当前 **3270** 条 `tool_name` 定义）；`all_route_defs()` 只保留 `tool_catalog::is_curated(name)` 为真的白名单。`CURATED_TOOLS` 经解析共 **65** 项：system 7、auth 25、identity 9、content 9、business 15。`tool_catalog.rs` 注释强调只缩小 MCP 面、不移除任何后端端点。
- **不暴露项**：根 crate `facade.rs` 的 `/api/v2/*` 不在 `crates/` 扫描范围，因此不进 OpenAPI / MCP 生成物（facade 注释口径）。

## 8. 数据库 schema 脚本约定

- 目录：`oa4rust/backend/migrations/`。顶层 **249** 个 `.sql`：**132** 正向 + **117** `*_rollback.sql`；另有 `archive/`（5 个 `.sql`，自动迁移忽略）。最大正向 `130_general_approval.sql`。
- 命名：正向 `NNN_description.sql`；回滚 `NNN_description_rollback.sql`（启动时忽略）。同一编号可有多份（历史如 006、007）。
- 运行器（`shared_db/src/migrate.rs`）：目录默认编译期烘焙 `CARGO_MANIFEST_DIR/../../migrations`，可用 `MIGRATIONS_DIR` 覆盖；每条正向在独立事务执行，成功后写入 `schema_migrations`（`version`、`checksum` sha256、`execution_ms`、`applied_at`）。已应用且校验和一致 → skipped；**校验和漂移默认 loudly fail**，仅 `MIGRATIONS_ALLOW_CHECKSUM_DRIFT=1` 时告警并更新存储校验和。
- 启动流程只自动正向；`--migrate-only` 执行后退出；`--rollback-to <version>` 默认 dry-run 打印计划，`--apply` 才按最新→最旧在独立事务执行 `*_rollback.sql` 并删除对应 `schema_migrations` 行，任一条失败即停；目标 `0` 表示全部回滚。若计划内有缺失回滚文件或历史表被污染（重复版本/混入 `*_rollback.sql` 记录）则拒绝。
- **成对约定**：新增正向脚本应同时提供回滚。当前未配对的 15 个均为早期正向脚本：`001_create_auth_tables`、`002_seed_auth_data`、`005_org_tables`、`006_meeting_tables`、`006_org_updated_at`、`007_admin_seed`、`007_bbs_tables`、`007_secret_config`、`008_file_tables`、`015_create_x_custom`、`016_create_x_empower`、`021_fix_bbs_table_names`、`038_add_program_agent_app_meta`、`049_add_x_console_metric_xname`、`107_add_bbs_section_icon`；每个回滚文件都有对应正向。

## 9. 前端契约类型（TypeScript）

- 核心类型源：`oa4rust/frontend/packages/core/src/types.ts`（`OAUser`/`O2User`、`OrgGroup`、`PagedResponse`、`ApiResponse` 等）；`@oa4rust/core` 入口 `src/index.ts`，`@oa4rust/sdk` 导出 `.`、`./core`（兼容转发）、`./vue`（Vue 绑定）。
- 消费规则：移动端只复用契约类型（编译期擦除，避免拖入桌面运行时与双份 Vue）；桌面端正常引运行时。
- 契约守卫：`oa4rust/tests/contracts/schema.test.ts` + `schemas.json` / `fixtures.json` 校验形状；`route-methods.test.ts`、`desktop-endpoints.test.ts`、`mobile-endpoints.test.ts` 对账；`empty-catch-guard.test.ts` 防吞错；另有 `R78/R79/R83/appeal-status-fix` 等回归合同。
