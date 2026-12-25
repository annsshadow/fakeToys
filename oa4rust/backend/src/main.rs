// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::env;
use std::sync::Arc;

use anyhow::Context as _;
use axum::Router;
use axum::response::IntoResponse;
use mcp_server::tool_bridge::ToolBridge;
use openapi::ApiDoc;
use shared::db::create_pool;
use shared::middleware::{
    auth_middleware, authorize_middleware, rate_limit_middleware, security_headers_middleware,
    trace_middleware,
};
use std::sync::OnceLock;

use shared::rate_limit::RateLimiter;
use shared::session::SessionManager;
use tracing_subscriber::EnvFilter;
use utoipa_swagger_ui::{Config, SwaggerUi};

/// 第 44 轮：OpenAPI 文档是静态的（4733 个 path item），此前**每次请求**
/// 都重新 `ApiDoc::openapi().to_json()` 序列化一遍（数百 KB / 数十 ms）。
/// 启动后生成一次缓存；失败（编程错误，静态文档应恒定可生成）也缓存错误，
/// 不会每次请求重复付生成代价。
fn openapi_json() -> Result<&'static str, &'static str> {
    use utoipa::OpenApi;
    static CACHE: OnceLock<Result<String, String>> = OnceLock::new();
    CACHE
        .get_or_init(|| ApiDoc::openapi().to_json().map_err(|e| e.to_string()))
        .as_ref()
        .map(String::as_str)
        .map_err(String::as_str)
}

/// OpenAPI JSON endpoint handler.
async fn openapi_json_handler() -> Result<Vec<u8>, axum::response::Json<serde_json::Value>> {
    match openapi_json() {
        Ok(json) => Ok(json.as_bytes().to_vec()),
        Err(e) => Err(axum::Json(serde_json::json!({"error": e}))),
    }
}

/// 2026-11-15：文档路由（OpenAPI JSON + Swagger UI 页面）。
///
/// 刻意**不用** `SwaggerUi::url("/openapi.json", ApiDoc::openapi())`：那个写法会替
/// 同名路径再注册一条 GET 路由，与下面 `.route("/openapi.json", ...)` 重叠，
/// `Router::merge` 会直接 panic；而且会在启动时第二次生成 4733 个 path item。
/// 改成 `Config::new(["/openapi.json"])` 只把页面指向既有端点：
/// Swagger UI 只挂 `/swagger-ui`、`/swagger-ui/`、`/swagger-ui/{*rest}` 三条，
/// 文档本体仍走 `openapi_json()` 的 OnceLock 缓存。
fn docs_router() -> Router {
    Router::new()
        .route("/openapi.json", axum::routing::get(openapi_json_handler))
        .merge(SwaggerUi::new("/swagger-ui").config(Config::new(["/openapi.json"])))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("oa4rust=debug".parse()?))
        .init();

    dotenvy::dotenv().ok();

    let auth_config = shared::config::AuthConfig::from_env()
        .context("invalid browser authentication configuration")?;

    // 安全审计（2026-10）：AUTH_LEGACY_COMPAT 开启后密码验证与 SSO 解密会接受
    // 旧 MD5/DES/3DES 格式（一次性迁移期用途）。生产环境若开启须在日志留痕。
    if auth::password::legacy_compat_from_env() {
        tracing::warn!(
            "AUTH_LEGACY_COMPAT=true: legacy MD5/DES password hashes and 3DES SSO tokens accepted. \
             This is a one-time migration setting and should be disabled once data is migrated."
        );
    }

    let args: Vec<String> = env::args().collect();
    let http_flag = args.iter().any(|a| a == "--http");
    let migrate_only = args.iter().any(|a| a == "--migrate-only");
    // 回滚入口：`--rollback-to <version>` 默认 dry-run，`--apply` 才执行。
    let rollback_to = match args.iter().position(|a| a == "--rollback-to") {
        Some(i) => Some(args.get(i + 1).cloned().ok_or_else(|| {
            anyhow::anyhow!("--rollback-to requires a migration version argument")
        })?),
        None => None,
    };
    let apply_rollback = args.iter().any(|a| a == "--apply");
    if apply_rollback && rollback_to.is_none() {
        anyhow::bail!("--apply is only valid together with --rollback-to <version>");
    }
    if let Some(target) = &rollback_to
        && target.starts_with("--")
    {
        anyhow::bail!("--rollback-to requires a migration version argument, got {target}");
    }

    let pool = create_pool()
        .await
        .context("failed to create database pool")?;

    if let Some(target) = rollback_to {
        let report = shared::migrate::rollback_migrations(&pool, &target, apply_rollback)
            .await
            .context("failed to roll back database migrations")?;
        println!(
            "rollback {}: target {}, {} migration(s) {}",
            if report.dry_run { "dry-run" } else { "applied" },
            report.keep.as_deref().unwrap_or("0 (empty)"),
            report.planned.len(),
            if report.dry_run {
                "would be rolled back"
            } else {
                "rolled back"
            }
        );
        for f in &report.planned {
            println!("  {f}");
        }
        if report.dry_run {
            println!("dry-run only: re-run with --apply to execute the rollback");
        }
        return Ok(());
    }

    // 启动时自行应用数据库迁移（幂等），无需手工执行 SQL。
    let report = shared::migrate::run_migrations(&pool)
        .await
        .context("failed to run database migrations")?;
    tracing::info!(
        "migrations: {} applied, {} already applied (skipped)",
        report.applied.len(),
        report.skipped.len()
    );

    if migrate_only {
        tracing::info!("migrate-only requested; exiting after applying migrations");
        return Ok(());
    }

    let session_manager = SessionManager::with_pool_and_config(pool.clone(), auth_config.clone());
    let rate_limiter = RateLimiter::new();

    // 单实例部署（2026-10-28 决策）：会话为内存 + PostgreSQL 持久化，
    // 限流为进程内计数，不再依赖外部缓存服务。
    tracing::info!(
        "single-instance mode: in-memory session store with PostgreSQL persistence, in-process rate limiting"
    );

    // plan002 U7b: LDAP_SYNC_ENABLE=true 时启动 LDAP 用户自动同步定时 worker（幂等）
    if ldap::sync::init_from_env(pool.clone()) {
        tracing::info!("LDAP user sync worker started (LDAP_SYNC_ENABLE=true)");
    }

    let app =
        oa4rust::create_app(pool.clone(), session_manager.clone(), rate_limiter.clone()).await?;

    // Mount OpenAPI JSON and Swagger UI before other layers（2026-11-15：UI 真正挂上）
    let app = app.merge(docs_router());

    // Optionally mount the MCP HTTP endpoint at /mcp when --http flag is present.
    let security_state = shared::middleware::SecurityState {
        session_manager: session_manager.clone(),
        rate_limiter: rate_limiter.clone(),
        pool: pool.clone(),
    };
    let app = if http_flag {
        let bridge = Arc::new(ToolBridge::new(pool, session_manager).await);
        // /mcp 在 create_app 之后挂载，不继承那里的层；这里单独套同一组请求防护，
        // 保证可选端点与主路由口径一致（R24 body limit + R31 超时/panic）。
        let body_limit = shared::middleware::request_body_limit_from_env()?;
        let timeout = shared::middleware::request_timeout_from_env()?;
        app.merge(mcp_app(bridge, security_state, body_limit, timeout))
    } else {
        app
    };

    // ── 静态文件服务（前端构建产物）─────────────────────────────────────
    // OA4RUST_WEB_DIST 环境变量指定 dist 目录，默认相对于二进制位置
    // （backend/target/{debug,release}/）向上三级到 oa4rust/，再进 frontend/dist/web。
    // SPA 深链回退：仅 GET/HEAD 的 /login、/app/** 等前端路由刷新时回 index.html；
    // 非 GET/HEAD 与 /api/**、/ws/**、/oa4rust-api/**、/oa4rust-ws/**、/mcp/** 未知路径
    // 保持 404（API/WS/MCP 客户端不应收到 HTML，写请求也不应被静默当成前端路由）。
    // 前端构建产物以 /oa4rust/ 为 base，静态托管兼顾带前缀与经 nginx 去前缀的路径。
    let web_dist =
        env::var("OA4RUST_WEB_DIST").unwrap_or_else(|_| "../../../frontend/dist/web".to_string());
    let web_dist_root = std::path::PathBuf::from(&web_dist);
    // 第 45 轮：index.html 内存缓存（SPA 深链每次请求都可能回读它）。
    // 用 mtime 判失效：构建产物被替换后下一次请求自动重读。
    let index_cache = Arc::new(SpaIndexCache::new(web_dist_root.join("index.html")));
    let spa = tower::service_fn(move |req: axum::http::Request<axum::body::Body>| {
        let web_dist_root = web_dist_root.clone();
        let index_cache = index_cache.clone();
        async move {
            Ok::<_, std::convert::Infallible>(spa_response(req, web_dist_root, index_cache).await)
        }
    });
    let app = app.fallback_service(spa);
    tracing::info!(web_dist, "static frontend files mounted with SPA fallback");

    // 监听地址默认 0.0.0.0:3000；OA4RUST_BIND_ADDR 供部署与重启回归使用。
    let bind_addr = env::var("OA4RUST_BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".to_string());
    // C2 硬失败门禁：仅当 --http 把 DB 直通的 MCP 子应用挂上来时生效。
    // 绑定非回环且未配置 MCP_API_KEY（/mcp 子应用的 header 门禁）时拒绝启动，
    // 将原 warn 升级为 fail；默认（不带 --http）的主服务有完整 session 鉴权，
    // 不受此门禁影响。
    if http_flag {
        if let Err(msg) = mcp_server::runtime_guard::validate_bind_security(
            &bind_addr,
            env::var("MCP_API_KEY").ok().as_deref(),
        ) {
            return Err(anyhow::anyhow!(msg));
        }
    }
    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    tracing::info!("listening on {}", listener.local_addr()?);
    // 优雅停机：SIGINT/SIGTERM 后停止接新连接，等在途请求跑完（最多 10s），
    // 再通知并排空 automation outbox 后台 worker（F3）。
    let shutdown = async {
        shared::graceful::shutdown_signal().await;
        processplatform_service_processing::automation_outbox::request_outbox_worker_shutdown();
    };
    shared::graceful::serve_router_with_shutdown(
        listener,
        app,
        shared::graceful::DEFAULT_GRACE_PERIOD,
        shutdown,
    )
    .await?;
    // 排空窗口默认覆盖单次最大投递超时（60s）+ 余量，可由 AUTOMATION_OUTBOX_DRAIN_SECS 覆盖；
    // 超时返回 false 时记 error（租约到期后由其它 worker 重试，不静默截断在途投递）。
    if !processplatform_service_processing::automation_outbox::await_outbox_worker_drain(
        processplatform_service_processing::automation_outbox::outbox_drain_timeout(),
    )
    .await
    {
        tracing::error!("automation outbox worker 未在排空窗口内退出，进程即将退出");
    }

    Ok(())
}

/// 请求层防护：与 `create_app` 同口径的超时 + panic 收敛 + body 上限。
///
/// `/mcp` 是在 `create_app` 之后 merge 的独立子应用，主路由的层不会包住它；
/// 修前只有 body limit 与鉴权/限流/日志，漏了 R5 超时与 R11 panic 收敛 ——
/// 工具调用卡在慢库/池等待时会无限挂，panic 会直接断连。
fn apply_mcp_request_guards(
    router: Router,
    timeout: Option<std::time::Duration>,
    body_limit: usize,
) -> Router {
    // 与 create_app 相同顺序：panic 在内层（先收敛），超时在外一层，body 上限在最外。
    let router = shared::panic_guard::apply_panic_guard(router);
    let router = shared::middleware::apply_request_timeout(router, timeout);
    shared::middleware::apply_body_limit(router, body_limit)
}

/// /mcp 子应用与主路由同构的认证 / 鉴权 / CSRF / 限流层。
///
/// 抽成独立函数是为了让测试能对**同一套层**断言「普通登录用户调
/// person_create 必须 403」，而不必构造真实 ToolBridge（构建它需要真库）。
fn apply_mcp_auth_layers(
    router: Router,
    security_state: &shared::middleware::SecurityState,
) -> Router {
    use axum::middleware;
    router
        .layer(middleware::from_fn_with_state(
            security_state.clone(),
            authorize_middleware,
        ))
        .layer(middleware::from_fn_with_state(
            security_state.clone(),
            auth_middleware,
        ))
        .layer(middleware::from_fn_with_state(
            security_state.clone(),
            shared::middleware::csrf_middleware,
        ))
        .layer(middleware::from_fn_with_state(
            security_state.clone(),
            rate_limit_middleware,
        ))
}

/// Build the MCP HTTP sub-application mounted at /mcp.
/// The caller's session is established by `apply_mcp_auth_layers` and forwarded
/// into the ToolBridge router, so per-route RBAC applies there too (t131 B1+B2).
fn mcp_app(
    bridge: Arc<ToolBridge>,
    security_state: shared::middleware::SecurityState,
    body_limit: usize,
    timeout: Option<std::time::Duration>,
) -> Router {
    use axum::middleware;
    use axum::routing::post;

    async fn mcp_handler(
        axum::extract::State(bridge): axum::extract::State<Arc<ToolBridge>>,
        axum::extract::Extension(session): axum::extract::Extension<shared::session::Session>,
        axum::extract::Json(req): axum::extract::Json<serde_json::Value>,
    ) -> axum::Json<serde_json::Value> {
        use mcp_server::tool_bridge::{JsonRpcResponse, ToolCallParams};

        let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
        let id = req.get("id").cloned();

        let result: Result<serde_json::Value, mcp_server::tool_bridge::McpError> = match method {
            "initialize" => {
                let result = serde_json::json!({
                    "protocolVersion": "2024-11-05",
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {"name": "oa4rust-mcp", "version": "0.1.0"}
                });
                Ok(result)
            }
            "tools/list" => {
                let tools = bridge.list_tools();
                Ok(serde_json::to_value(tools).unwrap_or(serde_json::json!([])))
            }
            "tools/call" => {
                let params = req.get("params").cloned().unwrap_or(serde_json::json!({}));
                let tool_call: ToolCallParams = match serde_json::from_value(params) {
                    Ok(p) => p,
                    Err(e) => {
                        return axum::Json(
                            JsonRpcResponse::err(id, -32600, format!("invalid params: {}", e))
                                .into_json_value(),
                        );
                    }
                };
                match bridge
                    .call_tool_with_session(tool_call, Some(session))
                    .await
                {
                    Ok(resp) => Ok(
                        serde_json::to_value(resp).unwrap_or(serde_json::json!({"content": []}))
                    ),
                    Err(e) => {
                        return axum::Json(
                            JsonRpcResponse::err(id, e.code, e.message).into_json_value(),
                        );
                    }
                }
            }
            _ => {
                return axum::Json(
                    JsonRpcResponse::err(id, -32601, format!("method not found: {}", method))
                        .into_json_value(),
                );
            }
        };

        match result {
            Ok(r) => axum::Json(JsonRpcResponse::ok(id, r).into_json_value()),
            Err(e) => axum::Json(JsonRpcResponse::err(id, e.code, e.message).into_json_value()),
        }
    }

    apply_mcp_request_guards(
        apply_mcp_auth_layers(
            Router::new().route("/mcp", post(mcp_handler).with_state(Arc::clone(&bridge))),
            &security_state,
        )
        .layer(middleware::from_fn(security_headers_middleware))
        .layer(middleware::from_fn(trace_middleware)),
        timeout,
        body_limit,
    )
}

/// SPA 静态服务的最小 mime 映射（按扩展名）
fn mime_for_path(path: &std::path::Path) -> &'static str {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "wasm" => "application/wasm",
        "map" => "application/json; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "webmanifest" => "application/manifest+json",
        _ => "application/octet-stream",
    }
}

/// 第 45 轮：SPA 入口页的内存缓存。`read()` 返回缓存字节，
/// 文件的 mtime 变化（构建产物被替换）时自动重读。
/// `state` 用类型别名收敛（clippy type_complexity）：
/// `(mtime, 缓存字节)` 的锁保护可选项，包装在 Arc 里供闭包共享。
type SpaIndexCacheState = Arc<tokio::sync::Mutex<Option<(std::time::SystemTime, Vec<u8>)>>>;

/// SPA 回退服务必须为哪些未知路径返回 404（不匹配任何业务路由时）。
/// 同时覆盖网关剥离 `/oa4rust-api`、`/oa4rust-ws` 前缀前后的写法与可选 `/mcp`，
/// 并对路径做 ASCII 大小写归一化，避免 `/MCP/...`、`/API/...` 被回退成 index.html。
fn spa_returns_404_for(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    ["/api", "/ws", "/oa4rust-api", "/oa4rust-ws", "/mcp"]
        .iter()
        .any(|prefix| path == *prefix || path.starts_with(&format!("{prefix}/")))
}

/// 未命中业务路由时的静态文件 / SPA 深链响应。非 GET/HEAD 直接 404，
/// 避免把未知 POST/PUT/DELETE 静默回成 index.html 200。
async fn spa_response(
    req: axum::http::Request<axum::body::Body>,
    web_dist_root: std::path::PathBuf,
    index_cache: Arc<SpaIndexCache>,
) -> axum::response::Response {
    if !matches!(
        *req.method(),
        axum::http::Method::GET | axum::http::Method::HEAD
    ) {
        return axum::http::StatusCode::NOT_FOUND.into_response();
    }
    let path = strip_frontend_base(req.uri().path());
    if spa_returns_404_for(path) {
        return axum::http::StatusCode::NOT_FOUND.into_response();
    }
    // 拒绝目录穿越（逐段精确匹配 ".."）
    if path.split('/').any(|segment| segment == "..") {
        return axum::http::StatusCode::FORBIDDEN.into_response();
    }
    let rel = path.trim_start_matches('/');
    let candidate = if rel.is_empty() {
        web_dist_root.join("index.html")
    } else {
        web_dist_root.join(rel)
    };
    // 命中静态文件则原样返回；未命中回 index.html（SPA 深链）
    if let Ok(bytes) = tokio::fs::read(&candidate).await {
        let mime = mime_for_path(&candidate);
        let mut resp = axum::http::Response::builder()
            .header(axum::http::header::CONTENT_TYPE, mime)
            .body(axum::body::Body::from(bytes))
            .unwrap();
        // 第 45 轮：Vite 构建产物 `/assets/*` 带内容哈希，不可变。
        // 加 immutable 长缓存后浏览器不再回源验证；其余文件（index.html
        // 本身、public 下的无哈希资源）由 SPA 深链路径处理，不加缓存。
        if path.starts_with("/assets/") {
            resp.headers_mut().insert(
                axum::http::header::CACHE_CONTROL,
                axum::http::HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
        }
        return resp;
    }
    // 第 45 轮：index.html 走内存缓存（mtime 失效），不再每次磁盘读。
    match index_cache.read().await {
        Ok(bytes) => axum::http::Response::builder()
            .header(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")
            .body(axum::body::Body::from(bytes))
            .unwrap(),
        Err(_) => axum::http::StatusCode::NOT_FOUND.into_response(),
    }
}

/// 去掉前端 Vite base（`/oa4rust`），让二进制直接托管构建产物时
/// `/oa4rust/assets/*` 与 `/oa4rust/login` 也能命中 dist 与深链回退。
/// 经 nginx 去掉前缀后的 `/assets/*`、`/login` 保持原样。
fn strip_frontend_base(path: &str) -> &str {
    if path == "/oa4rust" {
        "/"
    } else if path.starts_with("/oa4rust/") {
        // 原串第 8 字节起即带前导斜杠，直接返回借用切片
        &path["/oa4rust".len()..]
    } else {
        path
    }
}

struct SpaIndexCache {
    path: std::path::PathBuf,
    state: SpaIndexCacheState,
}

impl SpaIndexCache {
    fn new(path: std::path::PathBuf) -> Self {
        Self {
            path,
            state: Arc::new(tokio::sync::Mutex::new(None)),
        }
    }

    async fn read(&self) -> std::io::Result<Vec<u8>> {
        let mut guard = self.state.lock().await;
        let mtime = tokio::fs::metadata(&self.path).await?.modified()?;
        if let Some((cached_mtime, bytes)) = guard.as_ref() {
            if *cached_mtime == mtime {
                return Ok(bytes.clone());
            }
        }
        let bytes = tokio::fs::read(&self.path).await?;
        *guard = Some((mtime, bytes.clone()));
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openapi_json_is_stable_and_contains_paths() {
        // 第 44 轮：缓存后的两次读取必须返回同一份静态文档（OnceLock）。
        let first = openapi_json().expect("openapi json 应可生成");
        let second = openapi_json().expect("openapi json 再次生成");
        assert_eq!(first, second, "缓存命中必须返回同一份文档");
        // raw string 写法：避免 quoted_key_guard 误报转义引号键（O3）
        assert!(first.contains(r#""paths""#), "OpenAPI 文档应包含 paths");
        assert!(first.len() > 1000, "文档应包含全部路由（不应是空文档）");
    }
}

#[cfg(test)]
mod spa_cache_tests {
    use super::*;
    use tower::ServiceExt;

    #[test]
    fn spa_fallback_serves_frontend_routes_and_rejects_api_ws() {
        assert!(
            spa_returns_404_for("/api/unknown"),
            "未知 API 不应返回 HTML"
        );
        assert!(spa_returns_404_for("/ws/unknown"), "未知 WS 不应返回 HTML");
        assert!(
            spa_returns_404_for("/oa4rust-api/unknown"),
            "带网关前缀的未知 API 不应返回 HTML"
        );
        assert!(
            spa_returns_404_for("/oa4rust-ws/unknown"),
            "带网关前缀的未知 WS 不应返回 HTML"
        );
        assert!(spa_returns_404_for("/mcp"), "可选 MCP 路由不应回退 HTML");
        assert!(
            spa_returns_404_for("/MCP/tools"),
            "MCP 前缀大小写变体也不应回退 HTML"
        );
        assert!(
            spa_returns_404_for("/API/unknown"),
            "API 前缀大小写变体也不应回退 HTML"
        );
        assert!(!spa_returns_404_for("/login"), "登录深链必须回 index.html");
        assert!(
            !spa_returns_404_for("/assets/app.js"),
            "静态资源必须可被读取"
        );
    }

    #[test]
    fn spa_fallback_strips_frontend_base() {
        assert_eq!(strip_frontend_base("/oa4rust"), "/");
        assert_eq!(strip_frontend_base("/oa4rust/login"), "/login");
        assert_eq!(
            strip_frontend_base("/oa4rust/assets/index-DxbkZrsd.js"),
            "/assets/index-DxbkZrsd.js"
        );
        assert_eq!(strip_frontend_base("/api/unknown"), "/api/unknown");
    }

    #[tokio::test]
    async fn spa_fallback_http_service_rejects_mutating_methods_and_unknown_prefixes() {
        let dir =
            std::env::temp_dir().join(format!("oa4rust-spa-http-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        struct TempDirGuard(std::path::PathBuf);
        impl Drop for TempDirGuard {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _dir_guard = TempDirGuard(dir.clone());
        std::fs::write(dir.join("index.html"), "<html>spa</html>").unwrap();
        std::fs::write(dir.join("assets/app.js"), "console.log('ok')").unwrap();

        let index_cache = Arc::new(SpaIndexCache::new(dir.join("index.html")));
        let mut svc = tower::service_fn({
            let root = dir.clone();
            let cache = Arc::clone(&index_cache);
            move |req: axum::http::Request<axum::body::Body>| {
                let root = root.clone();
                let cache = Arc::clone(&cache);
                async move { Ok::<_, std::convert::Infallible>(spa_response(req, root, cache).await) }
            }
        });

        async fn send_spa<S>(
            svc: &mut S,
            method: axum::http::Method,
            uri: &'static str,
        ) -> axum::response::Response
        where
            S: tower::Service<
                    axum::http::Request<axum::body::Body>,
                    Response = axum::response::Response,
                    Error = std::convert::Infallible,
                >,
        {
            let req = axum::http::Request::builder()
                .method(method)
                .uri(uri)
                .body(axum::body::Body::empty())
                .unwrap();
            svc.ready().await.unwrap().call(req).await.unwrap()
        }

        let get_login = send_spa(&mut svc, axum::http::Method::GET, "/login").await;
        assert_eq!(get_login.status(), axum::http::StatusCode::OK);
        assert_eq!(
            get_login
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .unwrap(),
            "text/html; charset=utf-8"
        );
        assert!(
            get_login
                .headers()
                .get(axum::http::header::CACHE_CONTROL)
                .is_none(),
            "index.html 深链不应带 immutable 长缓存"
        );
        let get_prefixed = send_spa(&mut svc, axum::http::Method::GET, "/oa4rust/login").await;
        assert_eq!(get_prefixed.status(), axum::http::StatusCode::OK);
        let get_asset = send_spa(&mut svc, axum::http::Method::GET, "/oa4rust/assets/app.js").await;
        assert_eq!(get_asset.status(), axum::http::StatusCode::OK);
        assert_eq!(
            get_asset
                .headers()
                .get(axum::http::header::CONTENT_TYPE)
                .unwrap(),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(
            get_asset
                .headers()
                .get(axum::http::header::CACHE_CONTROL)
                .unwrap(),
            "public, max-age=31536000, immutable",
            "带哈希的 /assets/* 必须带 immutable 长缓存"
        );
        let get_unprefixed_asset =
            send_spa(&mut svc, axum::http::Method::GET, "/assets/app.js").await;
        assert_eq!(get_unprefixed_asset.status(), axum::http::StatusCode::OK);
        assert_eq!(
            get_unprefixed_asset
                .headers()
                .get(axum::http::header::CACHE_CONTROL)
                .unwrap(),
            "public, max-age=31536000, immutable",
            "非前缀 /assets/* 也必须带 immutable 长缓存"
        );
        let head_login = send_spa(&mut svc, axum::http::Method::HEAD, "/login").await;
        assert_eq!(head_login.status(), axum::http::StatusCode::OK);

        for (method, uri) in [
            (axum::http::Method::GET, "/api/unknown"),
            (axum::http::Method::GET, "/oa4rust-api/unknown"),
            (axum::http::Method::GET, "/ws/unknown"),
            (axum::http::Method::GET, "/oa4rust-ws/unknown"),
            (axum::http::Method::POST, "/unknown"),
            (axum::http::Method::POST, "/api/nonexistent"),
            (axum::http::Method::POST, "/login"),
            (axum::http::Method::PUT, "/login"),
            (axum::http::Method::PUT, "/unknown"),
            (axum::http::Method::PUT, "/api/nonexistent"),
            (axum::http::Method::DELETE, "/login"),
            (axum::http::Method::DELETE, "/unknown"),
            (axum::http::Method::DELETE, "/api/nonexistent"),
            (axum::http::Method::PATCH, "/unknown"),
            (axum::http::Method::OPTIONS, "/unknown"),
            (axum::http::Method::TRACE, "/unknown"),
            (axum::http::Method::GET, "/mcp"),
            (axum::http::Method::GET, "/MCP/tools"),
            (axum::http::Method::GET, "/API/unknown"),
        ] {
            let resp = send_spa(&mut svc, method.clone(), uri).await;
            assert_eq!(
                resp.status(),
                axum::http::StatusCode::NOT_FOUND,
                "{method} {uri} 不应回退成 index.html"
            );
        }
        let traversal = send_spa(&mut svc, axum::http::Method::GET, "/assets/../index.html").await;
        assert_eq!(
            traversal.status(),
            axum::http::StatusCode::FORBIDDEN,
            "目录穿越段必须 403"
        );
        for uri in ["/../etc/passwd", "/oa4rust/../etc/passwd"] {
            let resp = send_spa(&mut svc, axum::http::Method::GET, uri).await;
            assert_eq!(
                resp.status(),
                axum::http::StatusCode::FORBIDDEN,
                "{uri} 目录穿越必须 403"
            );
        }
    }

    #[tokio::test]
    async fn index_cache_serves_cached_bytes_until_mtime_changes() {
        let dir = std::env::temp_dir().join(format!("oa4rust-spa-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("index.html");
        std::fs::write(&path, "<html>v1</html>").unwrap();

        let cache = SpaIndexCache::new(path.clone());
        let first = cache.read().await.unwrap();
        let second = cache.read().await.unwrap();
        assert_eq!(first, b"<html>v1</html>");
        assert_eq!(second, b"<html>v1</html>", "mtime 不变应命中缓存");

        // 改文件内容（mtime 变化）→ 下次读取必须拿到新内容。
        std::fs::write(&path, "<html>v2</html>").unwrap();
        let third = cache.read().await.unwrap();
        assert_eq!(third, b"<html>v2</html>", "mtime 变化后必须重读磁盘");

        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// R31：/mcp 子应用必须和主路由一样有超时 / panic 收敛 / body 上限。
/// 这里用与 `mcp_app` 相同的 `apply_mcp_request_guards` 组装一组测试路由，
/// 直接验证这三层真的生效。
#[cfg(test)]
mod mcp_guard_tests {
    use super::{apply_mcp_auth_layers, apply_mcp_request_guards};
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use axum::routing::{get, post};
    use shared::middleware::SecurityState;
    use shared::rate_limit::RateLimiter;
    use shared::session::SessionManager;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};
    use tower::ServiceExt;

    async fn mcp_boom() -> &'static str {
        panic!("mcp panic")
    }

    fn guarded_router(timeout: Option<Duration>, body_limit: usize) -> Router {
        apply_mcp_request_guards(
            Router::new()
                .route(
                    "/mcp/slow",
                    get(|| async {
                        tokio::time::sleep(Duration::from_millis(500)).await;
                        "slow"
                    }),
                )
                .route("/mcp/boom", get(mcp_boom))
                .route("/mcp/ok", get(|| async { "ok" }))
                .route("/mcp/echo", post(|body: String| async move { body })),
            timeout,
            body_limit,
        )
    }

    #[tokio::test]
    async fn mcp_slow_handler_is_cut_off_with_408() {
        let app = guarded_router(Some(Duration::from_millis(50)), 2048);
        let started = Instant::now();
        let resp = app
            .oneshot(
                Request::builder()
                    .uri("/mcp/slow")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::REQUEST_TIMEOUT);
        assert!(
            started.elapsed() < Duration::from_millis(300),
            "超时应在上界附近返回，实际 {:?}",
            started.elapsed()
        );
    }

    #[tokio::test]
    async fn mcp_panic_is_500_envelope_and_service_survives() {
        let app = guarded_router(None, 2048);
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/mcp/boom")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let raw = axum::body::to_bytes(resp.into_body(), 4096).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(body["type"], "error");
        assert_eq!(body["message"], "internal server error");

        // panic 之后服务仍然可用（不是断连/带崩进程）。
        let resp = app
            .oneshot(
                Request::builder()
                    .uri("/mcp/ok")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn mcp_oversized_body_is_413() {
        let app = guarded_router(None, 16);
        let resp = app
            .oneshot(
                Request::post("/mcp/echo")
                    .header("content-length", "1024")
                    .body(Body::from("x".repeat(1024)))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::PAYLOAD_TOO_LARGE);
    }

    /// t131 A1：/mcp 必须在 authorize 层强制 admin，而不是只要求登录。
    ///
    /// RED（修前）：普通登录用户带合法会话 POST /mcp 的 tools/call →
    /// 200 且 handler 被调用（ToolBridge 内部路由无身份校验）。
    /// GREEN（/mcp 注册为 Admin 后）：403，且 handler 从未被调用。
    #[tokio::test]
    async fn mcp_tools_call_requires_admin_before_dispatch() {
        let session_manager = SessionManager::new();
        session_manager
            .create_session("normal-user".to_string(), "normal-token".to_string())
            .await
            .expect("内存会话创建不应失败");
        let state = SecurityState {
            session_manager,
            rate_limiter: RateLimiter::new(),
            pool: shared::db::mock_pool(),
        };

        let dispatched = Arc::new(AtomicBool::new(false));
        let flag = dispatched.clone();
        let app = apply_mcp_auth_layers(
            Router::new().route(
                "/mcp",
                post(move |body: String| {
                    let flag = flag.clone();
                    async move {
                        if body.contains("person_create") {
                            flag.store(true, Ordering::SeqCst);
                            "person_create dispatched"
                        } else {
                            "other"
                        }
                    }
                }),
            ),
            &state,
        );

        // t249 ⑤：无会话请求在 auth 层就被拒绝，不得到达派发 handler。
        let resp = app
            .clone()
            .oneshot(
                Request::post("/mcp")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"person_create","arguments":{"name":"x"}}}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            StatusCode::UNAUTHORIZED,
            "无会话请求不得经 /mcp 派发"
        );
        assert!(
            !dispatched.load(Ordering::SeqCst),
            "无会话请求不得到达派发 handler"
        );

        let resp = app
            .oneshot(
                Request::post("/mcp")
                    .header("authorization", "Bearer normal-token")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"person_create","arguments":{"name":"x"}}}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            StatusCode::FORBIDDEN,
            "普通登录用户不得经 /mcp 派发 person_create"
        );
        assert!(
            !dispatched.load(Ordering::SeqCst),
            "被拒绝的请求不得到达派发 handler"
        );
    }
}

#[cfg(test)]
mod docs_router_tests {
    use super::docs_router;
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;
    use utoipa_swagger_ui::{Config, SwaggerUi};

    async fn get(path: &str) -> (StatusCode, String) {
        let resp = docs_router()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = resp.status();
        let bytes = to_bytes(resp.into_body(), 4 * 1024 * 1024).await.unwrap();
        (status, String::from_utf8_lossy(&bytes).into_owned())
    }

    #[tokio::test]
    async fn swagger_ui_page_is_served_and_points_at_the_cached_openapi_endpoint() {
        let (redirect_status, _) = get("/swagger-ui").await;
        assert_eq!(redirect_status, StatusCode::SEE_OTHER, "裸路径应补斜杠");

        let (status, body) = get("/swagger-ui/").await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains("swagger-ui"), "页面应含 Swagger UI 挂载点");

        let (css_status, _) = get("/swagger-ui/swagger-ui.css").await;
        assert_eq!(css_status, StatusCode::OK, "vendored 静态资源应随页面可取");

        let (init_status, init) = get("/swagger-ui/swagger-initializer.js").await;
        assert_eq!(init_status, StatusCode::OK);
        assert!(
            init.contains("/openapi.json"),
            "初始化脚本应指向既有的缓存端点，而不是第二份文档路由"
        );
    }

    #[tokio::test]
    async fn openapi_json_endpoint_is_still_served_from_the_once_cache() {
        let (status, body) = get("/openapi.json").await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains(r#""paths""#));
        assert!(body.len() > 1000, "文档不应被 Swagger UI 换成空壳");
    }

    #[tokio::test]
    async fn swagger_ui_alone_registers_no_openapi_route() {
        // 反证臂：只用 SwaggerUi 自己那份 Router 时不应出现 /openapi.json。
        // 若这里变成 200，说明 `.url()` 形状被误用，merge 时会与 docs_router 的
        // .route 重叠而 panic。
        let standalone: axum::Router = axum::Router::from(
            SwaggerUi::new("/swagger-ui").config(Config::new(["/openapi.json"])),
        );
        let resp = standalone
            .oneshot(
                Request::builder()
                    .uri("/openapi.json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    }
}
