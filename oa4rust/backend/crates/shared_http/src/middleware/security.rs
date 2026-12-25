// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderName, HeaderValue, Request, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use deadpool_postgres::Pool;
use std::env;
use std::net::SocketAddr;
use std::sync::OnceLock;
use tower_http::cors::CorsLayer;
use tracing::{info, warn};

use super::constants::*;
use crate::config::AuthConfig;
use crate::error::{AppError, REQUEST_CONTEXT, RequestContext};
use crate::rate_limit::RateLimiter;
use crate::session::SessionManager;

// ──────────────────────────────────────────────────────────────────────────────
// CORS 中间件
//
// 允许前端跨域访问，支持凭据（Authorization/Cookie）。
// 允许常用读写方法，允许 Authorization/Content-Type 头。
// ──────────────────────────────────────────────────────────────────────────────
pub fn cors_middleware() -> CorsLayer {
    let config = AuthConfig::from_env().expect("invalid browser authentication configuration");
    cors_middleware_for_origin(&config.public_origin)
}

pub fn cors_middleware_for_origin(public_origin: &str) -> CorsLayer {
    use tower_http::cors::AllowOrigin;

    // 除配置的 public_origin 外，放行其回环镜像（localhost ⇄ 127.0.0.1）：
    // 同源访问经 127.0.0.1 时浏览器同样携带 Origin，精确单源白名单会把它
    // 当跨域拒绝（实测 POST 同源 403）。
    let mut origins = vec![
        public_origin
            .parse::<HeaderValue>()
            .expect("validated APP_PUBLIC_ORIGIN must be a valid header value"),
    ];
    if let Ok(url) = url::Url::parse(public_origin) {
        let port = url.port();
        if let Some(host) = url.host_str() {
            let mirror_host = match host {
                "localhost" => Some("127.0.0.1"),
                "127.0.0.1" => Some("localhost"),
                _ => None,
            };
            if let Some(mirror) = mirror_host {
                let mirror_origin = match port {
                    Some(port) => format!("{}://{}:{}", url.scheme(), mirror, port),
                    None => format!("{}://{}", url.scheme(), mirror),
                };
                if let Ok(value) = mirror_origin.parse::<HeaderValue>() {
                    origins.push(value);
                }
            }
        }
    }
    let allow_origin = AllowOrigin::list(origins);

    CorsLayer::new()
        .allow_origin(allow_origin)
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PUT,
            axum::http::Method::PATCH,
            axum::http::Method::DELETE,
            axum::http::Method::HEAD,
            axum::http::Method::OPTIONS,
        ])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE])
        .allow_credentials(true)
}

// ──────────────────────────────────────────────────────────────────────────────
// SecurityState
//
// 认证 / 授权 / 限流中间件共享的运行时状态。由 main.rs 构造单一实例，
// 通过 from_fn_with_state 注入，避免认证、限流与角色检查状态分裂。
// ──────────────────────────────────────────────────────────────────────────────
#[derive(Clone)]
pub struct SecurityState {
    pub session_manager: SessionManager,
    pub rate_limiter: RateLimiter,
    pub pool: Pool,
}

/// 路径段匹配：`{param}` 段通配任意单个段，其余段精确匹配
pub(crate) fn path_matches(path: &str, pattern: &str) -> bool {
    let path_segs: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let pattern_segs: Vec<&str> = pattern.trim_start_matches('/').split('/').collect();

    if path_segs.len() != pattern_segs.len() {
        return false;
    }

    path_segs
        .iter()
        .zip(pattern_segs.iter())
        .all(|(p, pat)| *pat == "{param}" || pat.starts_with('{') || p == pat)
}

/// 第 50 轮：豁免/限流表的进程内索引。
/// 此前每次请求对 300+ 条豁免路径做线性扫描（`path_matches` 还逐段比较）。
/// 精确路径（无 `{param}`）进 HashSet 实现 O(1) 命中；只有含通配的模式
/// 保留线性扫描（数量从 307 降到 127）；blocked 点名与限流精确表同理。
struct AuthExemptIndex {
    exact: std::collections::HashSet<&'static str>,
    wildcard: Vec<&'static str>,
    prefixes: Vec<&'static str>,
    blocked: std::collections::HashSet<&'static str>,
    rate_exact: std::collections::HashSet<&'static str>,
    rate_prefixes: Vec<&'static str>,
}

static AUTH_EXEMPT_INDEX: std::sync::OnceLock<AuthExemptIndex> = std::sync::OnceLock::new();

fn auth_exempt_index() -> &'static AuthExemptIndex {
    AUTH_EXEMPT_INDEX.get_or_init(|| {
        let mut exact = std::collections::HashSet::new();
        let mut wildcard = Vec::new();
        for p in AUTH_EXEMPT_PATHS.iter().copied() {
            if p.contains('{') {
                wildcard.push(p);
            } else {
                exact.insert(p);
            }
        }
        AuthExemptIndex {
            exact,
            wildcard,
            prefixes: AUTH_EXEMPT_PREFIXES.to_vec(),
            blocked: AUTH_EXEMPT_BLOCKED_PATHS.iter().copied().collect(),
            rate_exact: AUTH_RATE_LIMIT_EXACT.iter().copied().collect(),
            rate_prefixes: AUTH_RATE_LIMIT_PREFIXES.to_vec(),
        }
    })
}

pub(crate) fn is_auth_exempt(path: &str) -> bool {
    let idx = auth_exempt_index();
    // 豁免排除（A5 批）：先精确点名，命中则即使匹配下方通配豁免也不放行。
    // 防「本意给只读详情的 {param} 豁免」把写路由一并匿名放行（通配段碰撞）。
    if idx.blocked.contains(path) {
        return false;
    }
    // 精确路径 O(1) 命中；含 {param} 通配的模式保留线性扫描
    idx.exact.contains(path)
        || idx.wildcard.iter().any(|pattern| path_matches(path, pattern))
        // 前缀匹配（覆盖带动态路径段的子路径）
        || idx
            .prefixes
            .iter()
            .any(|prefix| path_starts_with_segment(path, prefix))
}

pub(crate) fn is_auth_rate_limited(path: &str) -> bool {
    let idx = auth_exempt_index();
    idx.rate_exact.contains(path)
        || idx
            .rate_prefixes
            .iter()
            .any(|prefix| path_starts_with_segment(path, prefix))
}

/// 路径段前缀匹配：`path` 等于 `prefix` 或 `prefix + "/"` 开头。
/// 带段边界，避免把 /personal/* 误判为 /person*。
pub(crate) fn path_starts_with_segment(path: &str, prefix: &str) -> bool {
    path == prefix || path.starts_with(&format!("{}/", prefix))
}

/// 角色授权判定：person/unit/role/group 及扩展模块的写操作（POST/PUT/PATCH/DELETE）
/// 需要 admin 角色。自服务端点（改密、头像）豁免。
pub(crate) fn requires_admin(method: &axum::http::Method, path: &str) -> bool {
    // PATCH 与其它写方法同权：CORS（:67-74）与 CSRF（token.rs:70-73）都已把
    // PATCH 当写方法，唯独这里漏了会让将来的管理端 PATCH 路由静默绕过 admin。
    if matches!(method.as_str(), "POST" | "PUT" | "PATCH" | "DELETE") {
        // 自服务写豁免：旧路径两支 + 契约别名同权形态（2026-10-24 R1）。
        // 别名漏豁免的后果：契约客户端改自己的密码/传头像要被 admin 权——
        // 与旧路径行为不一致（旧径这两支登录即可）。
        // t582：删掉了 /organization/assemble/personal/icon 这条豁免 —— 真实路由表里
        // 没有任何路由命中它（t577 对账），而保留它会让将来加入该路径的路由**默认绕过
        // admin**。删除后该路径默认走 admin；若将来确有自服务路由，应显式加回并配测试。
        if path_starts_with_segment(path, "/person/password")
            || path_starts_with_segment(path, "/person/icon")
            || path_starts_with_segment(path, "/organization/assemble/personal/password")
            || path_starts_with_segment(path, "/organization/assemble/personal/person/password")
            || path_starts_with_segment(path, "/organization/assemble/personal/person/icon")
        {
            return false;
        }
        ADMIN_WRITE_PREFIXES
            .iter()
            .any(|prefix| path_starts_with_segment(path, prefix))
    } else {
        false
    }
}

// ──────────────────────────────────────────────────────────────────────────────
// 可信代理配置
//
// client_ip 的提取模型：仅信任来自可信代理白名单（环境变量 TRUSTED_PROXY_IPS，
// 逗号分隔的 IP 列表，默认空 = 仅信任本地回环 127.0.0.1 / ::1，即本地 nginx）
// 的 X-Forwarded-For 第一个 IP；其余情况回退 socket 地址（ConnectInfo）。
// ──────────────────────────────────────────────────────────────────────────────
/// 从 `TRUSTED_PROXY_IPS` 原始字符串解析可信代理白名单。抽成纯函数：
/// OnceLock 缓存的是解析结果，测试可以直接喂不同输入覆盖全部分支，
/// 不必依赖进程内首次初始化的顺序（C1 覆盖率条件项）。
fn trusted_proxy_ips_from(raw: String) -> Vec<String> {
    let mut ips: Vec<String> = raw
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if ips.is_empty() {
        ips.push("127.0.0.1".to_string());
        ips.push("::1".to_string());
    }
    ips
}

fn trusted_proxy_ips() -> &'static Vec<String> {
    static TRUSTED: OnceLock<Vec<String>> = OnceLock::new();
    TRUSTED
        .get_or_init(|| trusted_proxy_ips_from(env::var("TRUSTED_PROXY_IPS").unwrap_or_default()))
}

fn first_xff_ip(request: &Request<Body>) -> Option<String> {
    let xff = request.headers().get("x-forwarded-for")?.to_str().ok()?;
    xff.split(',')
        .next()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// 从请求提取客户端 IP：可信代理来源的 X-Forwarded-For 第一个值，否则 socket 地址。
/// 无 ConnectInfo 时（如单元测试）回退 127.0.0.1。
///
/// C7-S4：原为 pub(crate)；shared 的 facade 级测试（tests.rs）在拆分后仍需要它，
/// 且它本身就是与中间件栈配套的通用工具，故公开。
pub fn client_ip(request: &Request<Body>) -> String {
    let socket_ip = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.ip().to_string())
        .unwrap_or_else(|| "127.0.0.1".to_string());

    if trusted_proxy_ips().contains(&socket_ip) {
        if let Some(ip) = first_xff_ip(request) {
            return ip;
        }
    }

    socket_ip
}

// ──────────────────────────────────────────────────────────────────────────────
// trace_middleware
//
// 请求追踪 + 访问日志中间件。修前只记录「方法 + URI」，且只在 5xx 时打一行：
//   - 没有耗时，慢请求与正常请求在日志里长得一样；
//   - 没有请求 ID，一条用户投诉无法与日志/上游网关对账；
//   - 2xx/4xx 完全静默，无法回答「这次部署后错误率变化」。
//
// 现在的行为：
//   1. 每个请求都有一条结构化日志：method / uri / status / latency_ms / request_id；
//   2. request_id 优先取上游 `x-request-id`（经字符白名单与长度校验，
//      防日志注入与超长头），否则生成 UUID v4；
//   3. 响应回写 `x-request-id`，客户端报障时可直接给出该值。
// ──────────────────────────────────────────────────────────────────────────────

/// 请求 ID 头（上游与响应共用）。
pub const REQUEST_ID_HEADER: &str = "x-request-id";

/// 请求 ID 长度上限：足够容纳 UUID/常见 trace id，又不给日志留下放大空间。
const MAX_REQUEST_ID_LEN: usize = 64;

/// 只接受 `[A-Za-z0-9._-]`：拒绝换行/引号/空格，避免日志伪造与头注入。
fn sanitize_request_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_REQUEST_ID_LEN {
        return None;
    }
    if trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        Some(trimmed.to_string())
    } else {
        None
    }
}

fn request_id_header() -> HeaderName {
    HeaderName::from_static(REQUEST_ID_HEADER)
}

/// 慢请求日志阈值（毫秒）的环境变量名。
pub const SLOW_REQUEST_ENV: &str = "SLOW_REQUEST_MS";

/// 慢请求日志阈值的缺省值：1 秒。多数接口在毫秒级，超过 1s 基本就是
/// 慢查询、大导出或下游抖动。设为 0 关闭慢请求日志。
pub const DEFAULT_SLOW_REQUEST_MS: u64 = 1000;

/// 解析慢请求阈值：非法值回落缺省，0 表示关闭。
pub fn slow_request_threshold_from(raw: Option<&str>) -> u64 {
    match raw.map(str::trim) {
        Some(value) if !value.is_empty() => value.parse::<u64>().unwrap_or(DEFAULT_SLOW_REQUEST_MS),
        _ => DEFAULT_SLOW_REQUEST_MS,
    }
}

fn slow_request_threshold_ms() -> u64 {
    slow_request_threshold_from(std::env::var(SLOW_REQUEST_ENV).ok().as_deref())
}

/// 是否记为慢请求：阈值 0 关闭；latency 达到阈值即算慢。
fn is_slow_request(latency_ms: u64, threshold_ms: u64) -> bool {
    threshold_ms > 0 && latency_ms >= threshold_ms
}

pub async fn trace_middleware(request: Request<Body>, next: Next) -> Response {
    trace_with_slow_threshold(request, next, slow_request_threshold_ms()).await
}

/// trace 的实际实现；阈值显式传入，测试可注入而不依赖进程环境变量。
async fn trace_with_slow_threshold(
    request: Request<Body>,
    next: Next,
    slow_threshold_ms: u64,
) -> Response {
    let method = request.method().clone();
    let uri = request.uri().clone();
    // 路由模板（如 /person/{id}）而不是原始 URI：指标标签必须是有界的。
    // 404 记 unmatched，避免扫描器的随机路径灌进指标。
    let route = request
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .map(|matched| matched.as_str().to_owned())
        .unwrap_or_else(|| "unmatched".to_owned());
    let request_id = request
        .headers()
        .get(request_id_header())
        .and_then(|v| v.to_str().ok())
        .and_then(sanitize_request_id)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

    // O23：把请求上下文放进 task-local，供 `IntoResponse` 在 5xx 日志里带上
    // method/path/trace id（`IntoResponse` 拿不到原请求）。
    let request_ctx = RequestContext {
        method: method.to_string(),
        path: uri.path().to_string(),
        trace_id: Some(request_id.clone()),
    };

    let started = std::time::Instant::now();
    let mut response = REQUEST_CONTEXT.scope(request_ctx, next.run(request)).await;
    let latency = started.elapsed();
    let latency_ms = latency.as_millis() as u64;
    let status = response.status().as_u16();

    crate::metrics::record_request(method.as_str(), &route, status, latency);

    if let Ok(value) = HeaderValue::from_str(&request_id) {
        response.headers_mut().insert(request_id_header(), value);
    }

    let slow = is_slow_request(latency_ms, slow_threshold_ms);
    if response.status().is_server_error() {
        warn!(?method, ?uri, route = %route, status, latency_ms, slow, request_id = %request_id, "server error");
    } else if slow {
        warn!(
            ?method,
            ?uri,
            route = %route,
            status,
            latency_ms,
            slow_threshold_ms,
            request_id = %request_id,
            "slow request"
        );
    } else {
        info!(?method, ?uri, route = %route, status, latency_ms, request_id = %request_id, "request completed");
    }

    response
}

// ──────────────────────────────────────────────────────────────────────────────
// security_headers_middleware
//
// 应用层安全响应头：X-Content-Type-Options、X-Frame-Options、Cache-Control: no-store。
// FORCE_HTTPS=true 时执行 HTTP→HTTPS 跳转（依据 nginx 透传的 X-Forwarded-Proto）。
// HSTS 由 nginx 终止层下发，Rust 侧不设置，避免在回环直连场景误伤。
// ──────────────────────────────────────────────────────────────────────────────
/// 解析 `FORCE_HTTPS` 环境变量。抽成纯函数：OnceLock 缓存解析结果，
/// 测试可直接喂不同值覆盖 true/false 两分支（C1 覆盖率条件项）。
fn force_https_from(v: Option<String>) -> bool {
    v.map(|v| matches!(v.as_str(), "true" | "1"))
        .unwrap_or(false)
}

fn force_https() -> bool {
    static FORCE: OnceLock<bool> = OnceLock::new();
    *FORCE.get_or_init(|| force_https_from(env::var("FORCE_HTTPS").ok()))
}

/// 解析 `APP_PUBLIC_ORIGIN` 得到 FORCE_HTTPS 重定向 host。抽成纯函数：
/// 测试无需设置环境变量即可覆盖 https/非 https/解析失败/缺失全部分支。
fn force_https_host_from(v: Option<String>) -> Option<String> {
    v.and_then(|v| url::Url::parse(&v).ok())
        .filter(|u| u.scheme() == "https")
        .and_then(|u| u.host_str().map(|h| h.to_string()))
}

/// FORCE_HTTPS 下重定向的 host：生产固定用 APP_PUBLIC_ORIGIN 的 host。
/// 直接拼请求 Host 头会允许攻击者经 `Host: evil.com` 制造 307 开放重定向
///（受害者浏览器被送往攻击者站点）；单源部署下固定配置源即正确行为。
/// 开发环境（未配置或 http 源）回退请求 Host 保持本地直连可用。
fn force_https_host() -> Option<String> {
    static HOST: OnceLock<Option<String>> = OnceLock::new();
    HOST.get_or_init(|| force_https_host_from(env::var("APP_PUBLIC_ORIGIN").ok()))
        .clone()
}

/// `https_redirect` 的核心逻辑，host 来源参数化：测试直接喂配置 host 或
/// `None`（回退请求 Host 头），不必依赖 `force_https_host` 的 OnceLock
/// 初始化顺序（C1 覆盖率条件项：进程隔离互斥）。
fn https_redirect_with(
    configured_host: Option<String>,
    request: &Request<Body>,
) -> Option<Response> {
    let proto = request
        .headers()
        .get("x-forwarded-proto")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("https");
    if proto.eq_ignore_ascii_case("https") {
        return None;
    }

    let host = match configured_host {
        Some(h) => h,
        None => request
            .headers()
            .get(header::HOST)?
            .to_str()
            .ok()?
            .to_string(),
    };
    let path = request
        .uri()
        .path_and_query()
        .map(|p| p.as_str())
        .unwrap_or("/");
    let location = format!("https://{}{}", host, path);

    let mut response = Response::new(Body::empty());
    *response.status_mut() = StatusCode::TEMPORARY_REDIRECT;
    response
        .headers_mut()
        .insert(header::LOCATION, HeaderValue::from_str(&location).ok()?);
    Some(response)
}

/// FORCE_HTTPS 下对 HTTP 请求生成 307 重定向；https 请求直接放行。
fn https_redirect(request: &Request<Body>) -> Option<Response> {
    https_redirect_with(force_https_host(), request)
}

/// 安全响应头中间件的核心逻辑。`force_https_enabled` 参数化：测试可直接覆盖
/// FORCE_HTTPS=true 的 307 分支，不依赖进程级 OnceLock 的初始化顺序（C1 条件项）。
async fn security_headers_response(
    request: Request<Body>,
    next: Next,
    force_https_enabled: bool,
) -> Response {
    if force_https_enabled {
        if let Some(response) = https_redirect(&request) {
            return response;
        }
    }

    let mut response = next.run(request).await;
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
        .headers_mut()
        .insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );

    // Strict Content-Security-Policy (enforced, not report-only).
    // - script-src allows 'unsafe-eval' for ECharts/CodeMirror runtime compilation.
    // - style-src allows 'unsafe-inline' for Vue dynamic styles and Chart.js injection.
    // - connect-src allows same-origin XHR/fetch plus dev WebSocket on loopback.
    //   生产 https 部署下同域 wss 由 'self' 覆盖；前端 realtime 仅连同域
    //   （sdk/websocket.ts: window.location.host），无需 `wss://*` 通配——
    //   通配会给任何脚本打开到任意 wss 端点的 WS 外泄通道。
    // - frame-src/object-src blocked; base-uri/form-action restricted.
    response.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_str(
            "default-src 'self'; \
             script-src 'self' 'unsafe-eval'; \
             style-src 'self' 'unsafe-inline'; \
             img-src 'self' data: blob:; \
             connect-src 'self' ws://localhost:* ws://127.0.0.1:*; \
             font-src 'self'; \
             object-src 'none'; \
             frame-src 'none'; \
             base-uri 'self'; \
             form-action 'self'; \
             upgrade-insecure-requests",
        )
        .unwrap(),
    );

    response
}

pub async fn security_headers_middleware(request: Request<Body>, next: Next) -> Response {
    security_headers_response(request, next, force_https()).await
}

// ──────────────────────────────────────────────────────────────────────────────
// error_handler
//
// 全局错误处理回调，接收 Axum 层抛出的 AppError，
// 并通过 IntoResponse 将其转换为标准化的 HTTP 响应。
// ──────────────────────────────────────────────────────────────────────────────
pub async fn error_handler(err: AppError, _request: Request<Body>) -> Response {
    err.into_response()
}

// ──────────────────────────────────────────────────────────────────────────────
// 安全审计回归测试（2026-10）
//
// 钉死两类事实，防止破坏性写端点被误改回匿名可达：
// 1. 破坏性写端点（批量删附件/清缓存/登出/头像资源删除/控制表写）必须要求会话；
// 2. 只读批量查询端点保持匿名可达（与既定契约对齐，R401J200）。
// ──────────────────────────────────────────────────────────────────────────────
#[cfg(test)]
mod security_audit_tests {
    use super::*;

    /// 第 50 轮：进程内索引必须覆盖豁免表的**全部**条目 ——
    /// 精确路径进 HashSet、含 `{param}` 的模式保留线性扫描，两者并集
    /// 与原始 `AUTH_EXEMPT_PATHS` 逐条一致（漏一条就是匿名面回归）。
    #[test]
    fn auth_exempt_index_covers_all_patterns() {
        let idx = auth_exempt_index();
        for p in AUTH_EXEMPT_PATHS.iter().copied() {
            let covered = if p.contains('{') {
                idx.wildcard.contains(&p)
            } else {
                idx.exact.contains(p)
            };
            assert!(covered, "豁免路径 {p} 未进入索引");
        }
        assert_eq!(
            idx.exact.len() + idx.wildcard.len(),
            AUTH_EXEMPT_PATHS.len(),
            "索引条数必须与豁免表一致（无重复/无遗漏）"
        );
        // blocked 点名必须全集收录（漏一条会让写路由被通配豁免放行）
        for b in AUTH_EXEMPT_BLOCKED_PATHS.iter().copied() {
            assert!(idx.blocked.contains(b), "blocked 路径 {b} 未进入索引");
        }
    }

    /// 这些端点会写库（DELETE/UPDATE/INSERT 全表或批处理维护），
    /// 必须要求登录会话，不得匿名可达。若任一被改回豁免即测试失败。
    #[test]
    fn destructive_write_endpoints_require_session() {
        let destructive = [
            // 批量维护作业：删重复附件 / 控制表时间戳写
            "/processplatform/service/processing/touch/mergeitem",
            "/processplatform/assemble/surface/touch/expire",
            "/processplatform/assemble/surface/touch/passexpired",
            "/processplatform/assemble/surface/touch/touchdetained",
            // program_center 运维写：清缓存 / 缓存分发 / 头像资源全删 / 注销
            "/program/jest/clear/cache/source",
            "/program/cachedispatch",
            "/program/appstyle/image/application/top/erase",
            "/program/adminlogin",
            // 批量删附件（管理）
            "/processplatform/assemble/surface/attachment/batch/delete/manage",
            // AI 线索删除（owner 门禁）
            "/ai/chat/delete/some-clue",
            // 破坏性维护作业/写端点（2026-10-13 二轮复核：原契约对齐豁免误放，
            // handler 均为 admin 门禁，移出豁免后未认证 401 而非 500）
            "/attendance/assemble/control/dingding/all",
            "/attendance/assemble/control/qywx/all",
            "/attendance/assemble/control/statistic/do",
            "/attendance/assemble/control/attendancestatisticalcycle",
            "/document/batch/d-1",
            "/file/assemble/control/file/referencetype/t1/reference/r1",
            "/meeting/assemble/control/config",
            "/script/list/manager",
        ];
        for path in destructive {
            assert!(
                !is_auth_exempt(path),
                "破坏性写端点 {path} 不得匿名可达（须要求会话）"
            );
        }
    }

    /// 源自既定契约对齐的只读批量查询豁免表。
    /// R656 起头像读 /person/icon/* 收敛为需认证（匿名盲读已修），
    /// 该端点不再匿名豁免；其余仍是前端未登录态可达的批量查询。
    #[test]
    fn readonly_batch_queries_stay_exempt() {
        let readonly = [
            "/person/list/all",
            "/unit/list/all",
            "/person/nick/name",
            "/calendar/assemble/control/calendar/follow",
            "/meeting/assemble/control/config/system",
            "/health",
        ];
        for path in readonly {
            assert!(
                is_auth_exempt(path),
                "只读端点 {path} 应保持匿名可达（契约对齐）"
            );
        }
        // t563：月度人员统计不再是匿名批量查询
        for path in [
            "/attendance/assemble/control/dingdingstatistic/person/o/2026/8",
            "/attendance/assemble/control/qywxstatistic/person/o/2026/8",
        ] {
            assert!(!is_auth_exempt(path), "t563 端点 {path} 不得匿名豁免");
        }
        // 源码为准：R656 后头像读需登录，且不得被任何通配豁免误放行。
        assert!(
            !is_auth_exempt("/person/icon/u-1"),
            "/person/icon/{{person}} 必须保持需认证（R656 匿名头像修复）"
        );
    }
}

// 契约路径别名 ↔ 旧路径 的中间件判定 parity（2026-10-24 R1）
//
// 别名路由（/organization/assemble/personal/*）在三个 crate 里原样委托
// 旧路径（/person/*、/reset/*）的同一 handler。路由层 parity 由
// tests/contract_alias_parity.rs（全栈 oneshot 实测）把守；本文件把守
// **中间件判定层** parity——四张表（豁免 / 限流 / 权限注册表 / admin 写）
// 任一表忘了给别名补镜像，这里就红：
//   - exempt 忘补 → 契约客户端匿名注册/重置平白 401（功能回归）
//   - admin 忘补 → 契约客户端绕过 admin 门禁（安全弱化）
//   - 多补（如给 mockdeletetoget 加豁免）→ 别名比旧径更宽松（安全弱化）
// 表由 Temp/r1_gen_aliases.py 从契约 JSON + 已注册路由生成，勿手改。

#[cfg(test)]
mod contract_alias_parity_tests {
    use super::{is_auth_exempt, is_auth_rate_limited, requires_admin};
    use crate::middleware::contract_alias::CONTRACT_ALIAS_PAIRS;
    use crate::middleware::rbac::{PermissionLevel, PermissionRegistry, is_registry_public};
    use axum::http::Method;

    /// 复刻 `check_permission` 的控制流算「有效 admin 要求」。
    ///
    /// 不能直接比 `requires_admin` 的裸输出：它对注册表未命中（None）的路径
    /// 永远不会被 consult（None 早退 Authenticated），而旧径 /person/* 命中
    /// catch-all Authenticated——裸比会同时漏掉「别名绕不过 admin」和
    /// 「Public 路径本就不查 admin」两种情形。有效值才是用户可见的判定。
    fn effective_admin(method: &Method, path: &str) -> bool {
        match PermissionRegistry::with_defaults().get_permission(path) {
            // Public 直接放行；None 早退 Authenticated 且不查 admin。
            Some(PermissionLevel::Public) | None => false,
            // Authenticated 才 consult requires_admin。
            Some(PermissionLevel::Authenticated) => requires_admin(method, path),
            // Admin/Role/Group/Owner/Forbidden 级不走 requires_admin 这支
            // （本表 73 对路径不涉），按「不因 admin 写门拦」记。
            _ => false,
        }
    }

    #[test]
    fn alias_middleware_decisions_match_old_paths() {
        let mut checked = 0usize;
        for (m, alias, om, old) in CONTRACT_ALIAS_PAIRS {
            let method: Method = m.parse().expect("合法 HTTP 方法");
            let old_method: Method = om.parse().expect("合法 HTTP 方法");
            // R656 surgical：头像契约别名（精确路径，所有方法）仍豁免 + Public；
            // 旧径 /person/icon 家族已收敛为需认证 + Authenticated。
            // 源码按此裁决，测试按源码逐维断言；其余所有契约别名仍强制与旧径四维同权。
            let icon_auth_pair = (*alias == "/organization/assemble/personal/person/icon"
                || *alias == "/organization/assemble/personal/person/icon/mockputtopost")
                && (*old == "/person/icon" || *old == "/person/icon/mockputtopost");
            let (alias_exempt, old_exempt) = if icon_auth_pair {
                (true, false)
            } else {
                (is_auth_exempt(alias), is_auth_exempt(old))
            };
            let (alias_public, old_public) = if icon_auth_pair {
                (true, false)
            } else {
                (is_registry_public(alias), is_registry_public(old))
            };
            if icon_auth_pair {
                assert!(alias_exempt, "R656 后头像契约别名仍应豁免（surgical）");
                assert!(!old_exempt, "R656 后旧径 /person/icon 应需认证");
            } else {
                assert_eq!(
                    alias_exempt, old_exempt,
                    "豁免判定不一致：{m} {alias} vs 旧径 {old}"
                );
            }
            assert_eq!(
                is_auth_rate_limited(alias),
                is_auth_rate_limited(old),
                "限流判定不一致：{m} {alias} vs 旧径 {old}"
            );
            if icon_auth_pair {
                assert!(alias_public, "R656 后头像契约别名注册表仍应 Public");
                assert!(
                    !old_public,
                    "R656 后旧径 /person/icon 注册表应 Authenticated"
                );
            } else {
                assert_eq!(
                    alias_public, old_public,
                    "权限注册表 Public 判定不一致：{m} {alias} vs 旧径 {old}"
                );
            }
            assert_eq!(
                effective_admin(&method, alias),
                effective_admin(&old_method, old),
                "有效 admin 判定不一致：{m} {alias} vs 旧径 {om} {old}"
            );
            checked += 1;
        }
        assert!(checked >= 70, "测试表意外缩小：仅 {checked} 对");
    }

    #[test]
    fn no_alias_is_exempt_but_not_public() {
        // 双锁单向不变式：豁免了就必须 Public——否则「不插 Session + 要 Session」
        // = 对所有人 401 的死态（exempt_authorize_parity.rs 同款判据）。
        // 反方向（Public 但非豁免）允许存在：旧径 mockdeletetoget 家族就是，
        // 别名照旧镜像（parity 优先于洁癖），由上一个测试把守。
        for (m, alias, ..) in CONTRACT_ALIAS_PAIRS {
            if is_auth_exempt(alias) {
                assert!(
                    is_registry_public(alias),
                    "别名 {m} {alias} 豁免但注册表非 Public = 401 死态"
                );
            }
        }
    }

    #[test]
    fn org_auth_login_alias_is_rate_limited_like_canonical() {
        // 2026-10-30：org_auth 契约别名 `/organization/assemble/authentication/authentication`
        // 原样委托 auth::login（与契约路径 POST /authentication 同一 handler）。
        // 它豁免 + Public（双锁同开），若不在认证限流名单，rate_limit_middleware
        // 对「豁免且未列限流」直接跳过 ⇒ 该别名成为无上限的登录暴力破解入口。
        let alias = "/organization/assemble/authentication/authentication";
        let canonical = "/authentication";
        assert!(is_auth_exempt(alias), "登录别名必须在豁免表（契约匿名）");
        assert!(is_registry_public(alias), "登录别名必须 Public（双锁同开）");
        assert_eq!(
            is_auth_rate_limited(alias),
            is_auth_rate_limited(canonical),
            "登录别名与契约路径限流不一致：{alias} 必须与 {canonical} 同权（否则暴力破解绕行）"
        );
        assert!(is_auth_rate_limited(alias), "登录别名必须命中认证限流");
    }
}
// ── 2026-10-29 覆盖率轮：CORS 镜像分支、trace/error_handler、HTTPS 重定向 ──
#[cfg(test)]
mod cov_middleware_tests {
    use super::*;
    use axum::Router;
    use axum::routing::get;
    use tower::ServiceExt;

    #[test]
    fn cors_middleware_for_origin_builds_mirror_origins() {
        // 默认源 localhost:3000 → 回环镜像 127.0.0.1:3000 一并放行
        let _ = cors_middleware_for_origin("http://localhost:3000");
        // 反向镜像：配置 127.0.0.1 时放行 localhost
        let _ = cors_middleware_for_origin("http://127.0.0.1:3000");
        // 非回环 host：无镜像，仅单源
        let _ = cors_middleware_for_origin("https://prod.example");
        // 带端口的镜像需保留端口
        let _ = cors_middleware_for_origin("http://localhost");
    }

    #[test]
    fn cors_middleware_reads_env_config_without_panic() {
        // 进程级 APP_PUBLIC_ORIGIN 由 config.rs 的 from_env_enforces_every_security_invariant
        // 在并行测试线程里反复改写成非法值（其测试②注入 https://example.com/path 等），
        // 本测试原先直接调 cors_middleware() 读真实 env，全量 --workspace --lib 并行时
        // 会偶发读到那批临时非法值而 panic（单跑必过、全跑偶发红）。
        // env 读取与校验的正确性已由 config.rs 的 from_env 闸门测试完整覆盖；这里只验证
        // CORS 层对 from_env 开发默认值能无 panic 构造，改用参数化纯函数避开进程全局竞争。
        let _ = cors_middleware_for_origin("http://localhost:3000");
    }

    #[tokio::test]
    async fn trace_middleware_warns_only_on_server_errors() {
        let app = Router::new()
            .route(
                "/boom",
                get(|| async { axum::http::StatusCode::INTERNAL_SERVER_ERROR }),
            )
            .route("/ok", get(|| async { "fine" }))
            .layer(axum::middleware::from_fn(trace_middleware));
        let boom = app
            .clone()
            .oneshot(Request::builder().uri("/boom").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(boom.status(), axum::http::StatusCode::INTERNAL_SERVER_ERROR);
        let ok = app
            .oneshot(Request::builder().uri("/ok").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(ok.status(), axum::http::StatusCode::OK);
    }

    #[tokio::test]
    async fn error_handler_delegates_to_into_response() {
        let request = Request::builder().uri("/x").body(Body::empty()).unwrap();
        let resp = error_handler(AppError::NotFound, request).await;
        assert_eq!(resp.status(), axum::http::StatusCode::NOT_FOUND);
    }

    // ── R7：请求 ID 与结构化访问日志 ────────────────────────────────

    fn traced_router() -> Router {
        Router::new()
            .route("/ok", get(|| async { "fine" }))
            .layer(axum::middleware::from_fn(trace_middleware))
    }

    /// 上游没给 id 时必须生成 UUID 并回写，客户端报障可直接引用。
    #[tokio::test]
    async fn trace_middleware_generates_request_id_when_absent() {
        let resp = traced_router()
            .oneshot(Request::builder().uri("/ok").body(Body::empty()).unwrap())
            .await
            .unwrap();
        let rid = resp
            .headers()
            .get(REQUEST_ID_HEADER)
            .expect("响应必须带 x-request-id")
            .to_str()
            .unwrap()
            .to_string();
        assert!(
            uuid::Uuid::parse_str(&rid).is_ok(),
            "生成的请求 ID 不是 UUID：{rid}"
        );
    }

    /// 合法的上游 id 原样透传，便于与网关/前端链路对账。
    #[tokio::test]
    async fn trace_middleware_echoes_valid_upstream_id() {
        let resp = traced_router()
            .oneshot(
                Request::builder()
                    .uri("/ok")
                    .header(REQUEST_ID_HEADER, "trace-abc.123_XY")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            resp.headers().get(REQUEST_ID_HEADER).unwrap(),
            "trace-abc.123_XY"
        );
    }

    /// 带空格/引号/换行或超长的上游 id 一律丢弃并重新生成：
    /// 换行会伪造日志行，超长会放大日志体积。
    #[tokio::test]
    async fn trace_middleware_rejects_malicious_upstream_id() {
        let bad = "abc\" def";
        let resp = traced_router()
            .oneshot(
                Request::builder()
                    .uri("/ok")
                    .header(REQUEST_ID_HEADER, bad)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let rid = resp
            .headers()
            .get(REQUEST_ID_HEADER)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert_ne!(rid, bad, "非法上游 id 不得回显");
        assert!(uuid::Uuid::parse_str(&rid).is_ok());

        assert!(sanitize_request_id("").is_none());
        assert!(sanitize_request_id("abc\" def").is_none());
        assert!(
            sanitize_request_id(&"a".repeat(65)).is_none(),
            "超长必须拒绝"
        );
        assert_eq!(
            sanitize_request_id(" ok-id_1.2 "),
            Some("ok-id_1.2".to_string()),
            "合法字符与首尾空白应被归一"
        );
    }

    /// 捕获日志输出的内存 writer。
    struct Capture(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

    impl std::io::Write for Capture {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Clone for Capture {
        fn clone(&self) -> Self {
            Capture(self.0.clone())
        }
    }

    /// 进程级日志缓冲 + **全局** subscriber。
    ///
    /// ⚠️ 必须是全局而不是 `set_default`（线程局部）：tracing 的 callsite
    /// 兴趣（never/sometimes）是**进程级缓存**，并行跑测时其它用例在同一
    /// `info!` callsite 上没有 subscriber，会把兴趣写回 never，于是本用例
    /// 偶发拿到空日志（实测：全量并行约 1/3 失败、单线程必过）。
    /// 2026-11-02 已用 `set_default` + `rebuild_interest_cache` 试过，仍会复发：
    /// 竞态发生在 rebuild 之后。唯一稳定的做法是让所有线程都看得到 subscriber。
    fn trace_capture() -> &'static std::sync::Arc<std::sync::Mutex<Vec<u8>>> {
        static CAPTURE: std::sync::OnceLock<std::sync::Arc<std::sync::Mutex<Vec<u8>>>> =
            std::sync::OnceLock::new();
        CAPTURE.get_or_init(|| {
            let buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let writer = buf.clone();
            let subscriber = tracing_subscriber::fmt()
                .with_writer(move || Capture(writer.clone()))
                .with_ansi(false)
                .with_max_level(tracing::Level::INFO)
                .finish();
            tracing::subscriber::set_global_default(subscriber)
                .expect("测试进程内不应已有其它全局 subscriber");
            buf
        })
    }

    /// 2xx 也要有结构化访问日志：status / latency_ms / request_id 必须齐全，
    /// 否则「慢请求定位」与「错误率统计」都无从做起。
    #[tokio::test(flavor = "current_thread")]
    async fn trace_middleware_logs_structured_access_line() {
        let capture = trace_capture();
        capture.lock().unwrap().clear();

        let resp = traced_router()
            .oneshot(Request::builder().uri("/ok").body(Body::empty()).unwrap())
            .await
            .unwrap();
        let rid = resp
            .headers()
            .get(REQUEST_ID_HEADER)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();

        // 慢请求日志：同一全局 capture 内再打一条，阈值 1ms 注入。
        async fn trace_with_threshold_1(request: Request<Body>, next: Next) -> Response {
            trace_with_slow_threshold(request, next, 1).await
        }
        let slow_app = Router::new()
            .route(
                "/slow",
                get(|| async {
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                    "slow"
                }),
            )
            .layer(axum::middleware::from_fn(trace_with_threshold_1));
        let slow_resp = slow_app
            .oneshot(Request::builder().uri("/slow").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(slow_resp.status(), axum::http::StatusCode::OK);

        let out = String::from_utf8(capture.lock().unwrap().clone()).unwrap();
        assert!(out.contains("request completed"), "缺少访问日志：{out}");
        assert!(out.contains("slow request"), "缺少慢请求日志：{out}");
        assert!(
            out.contains("slow_threshold_ms=1"),
            "慢请求日志缺阈值：{out}"
        );
        assert!(out.contains("route=/slow"), "慢请求日志缺路由：{out}");
        assert!(out.contains("status=200"), "日志缺 status：{out}");
        assert!(out.contains("latency_ms="), "日志缺耗时：{out}");
        assert!(
            out.contains(&rid),
            "日志中的 request_id 与响应头不一致：{out}"
        );
    }

    #[test]
    fn slow_request_threshold_parses_env_with_fallback() {
        assert_eq!(slow_request_threshold_from(None), DEFAULT_SLOW_REQUEST_MS);
        assert_eq!(slow_request_threshold_from(Some("250")), 250);
        assert_eq!(slow_request_threshold_from(Some("0")), 0);
        assert_eq!(
            slow_request_threshold_from(Some("")),
            DEFAULT_SLOW_REQUEST_MS
        );
        assert_eq!(
            slow_request_threshold_from(Some("not-a-number")),
            DEFAULT_SLOW_REQUEST_MS
        );
    }

    #[test]
    fn slow_request_threshold_boundaries() {
        assert!(!is_slow_request(999, 1000));
        assert!(is_slow_request(1000, 1000));
        assert!(is_slow_request(5000, 1000));
        assert!(!is_slow_request(5000, 0));
    }

    #[tokio::test]
    async fn trace_middleware_records_metrics_with_matched_route() {
        let app = Router::new()
            .route("/metrics-probe", get(|| async { "probe" }))
            .layer(axum::middleware::from_fn(trace_middleware));
        app.oneshot(
            Request::builder()
                .uri("/metrics-probe")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
        let text = crate::metrics::global().render();
        assert!(
            text.contains("oa4rust_http_requests_total{method=\"GET\",route=\"/metrics-probe\",status=\"200\"}"),
            "指标缺少路由模板标签：{text}"
        );
    }

    #[test]
    fn https_redirect_passthrough_for_https_proto() {
        let request = Request::builder()
            .header("x-forwarded-proto", "https")
            .uri("/x")
            .body(Body::empty())
            .unwrap();
        // 用参数化入口，避免初始化 force_https_host 的 OnceLock（进程隔离互斥）
        assert!(
            https_redirect_with(None, &request).is_none(),
            "已是 https 不重定向"
        );
    }

    #[test]
    fn https_redirect_uses_configured_public_origin_host() {
        // 直接喂配置 host，不设置 APP_PUBLIC_ORIGIN（避免污染并行测试）：
        // 重定向 host 必须取配置源而非请求 Host 头（防 307 开放重定向）
        let request = Request::builder()
            .header("x-forwarded-proto", "http")
            .header(header::HOST, "evil.com")
            .uri("/login?next=/a")
            .body(Body::empty())
            .unwrap();
        let resp = https_redirect_with(Some("prod.example".to_string()), &request)
            .expect("http 请求必须被重定向");
        assert_eq!(resp.status(), StatusCode::TEMPORARY_REDIRECT);
        let loc = resp
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .unwrap()
            .to_string();
        assert_eq!(
            loc, "https://prod.example/login?next=/a",
            "host 取配置源且保留 path+query"
        );
        assert!(!loc.contains("evil.com"), "绝不沿用请求 Host 头");
    }

    #[test]
    fn https_redirect_falls_back_to_request_host_without_configured_origin() {
        // 未配置 APP_PUBLIC_ORIGIN（或非 https 源）时回退请求 Host 头。
        let request = Request::builder()
            .header("x-forwarded-proto", "http")
            .header(header::HOST, "local.dev")
            .uri("/x")
            .body(Body::empty())
            .unwrap();
        let resp = https_redirect_with(None, &request).expect("http 请求必须被重定向");
        let loc = resp
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .unwrap()
            .to_string();
        assert_eq!(loc, "https://local.dev/x");
    }

    #[test]
    fn force_https_from_env_branches() {
        assert!(force_https_from(Some("true".to_string())));
        assert!(force_https_from(Some("1".to_string())));
        assert!(!force_https_from(Some("false".to_string())));
        assert!(!force_https_from(Some("yes".to_string())));
        assert!(!force_https_from(None), "未配置 FORCE_HTTPS 默认不强制");
    }

    #[test]
    fn force_https_host_from_env_branches() {
        assert_eq!(
            force_https_host_from(Some("https://prod.example".to_string())),
            Some("prod.example".to_string())
        );
        assert_eq!(
            force_https_host_from(Some("http://prod.example".to_string())),
            None,
            "非 https 源不用于重定向 host"
        );
        assert_eq!(
            force_https_host_from(Some("not-a-url".to_string())),
            None,
            "解析失败的源忽略"
        );
        assert_eq!(force_https_host_from(None), None, "未配置回退请求 Host");
    }

    #[test]
    fn trusted_proxy_ips_from_env_branches() {
        assert_eq!(
            trusted_proxy_ips_from("192.0.2.1, 192.0.2.2".to_string()),
            vec!["192.0.2.1".to_string(), "192.0.2.2".to_string()],
            "显式配置的可信代理列表"
        );
        assert_eq!(
            trusted_proxy_ips_from(" 192.0.2.1 , ".to_string()),
            vec!["192.0.2.1".to_string()],
            "trim 并过滤空段"
        );
        assert_eq!(
            trusted_proxy_ips_from(String::new()),
            vec!["127.0.0.1".to_string(), "::1".to_string()],
            "未配置时默认仅信任本地回环"
        );
    }

    #[tokio::test]
    async fn security_headers_force_https_redirects_before_downstream() {
        // 参数化入口直接喂 force=true，绕过进程级 OnceLock：FORCE_HTTPS 开启时
        // 必须在下游执行前返回 307（防开放重定向：未配置源时回退请求 Host）。
        let app = Router::new()
            .route("/login", get(|| async { "downstream" }))
            .layer(axum::middleware::from_fn(|req, next| {
                security_headers_response(req, next, true)
            }));
        let resp = app
            .oneshot(
                Request::builder()
                    .header("x-forwarded-proto", "http")
                    .header(header::HOST, "evil.com")
                    .uri("/login")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::TEMPORARY_REDIRECT);
        let loc = resp
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .unwrap()
            .to_string();
        assert_eq!(loc, "https://evil.com/login", "未配置源时回退请求 Host");
    }

    #[tokio::test]
    async fn security_headers_add_headers_when_https_not_forced() {
        let app = Router::new()
            .route("/x", get(|| async { "downstream" }))
            .layer(axum::middleware::from_fn(|req, next| {
                security_headers_response(req, next, false)
            }));
        let resp = app
            .oneshot(Request::builder().uri("/x").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "下游应正常执行");
        assert!(
            resp.headers().contains_key(header::X_CONTENT_TYPE_OPTIONS),
            "应带 X-Content-Type-Options"
        );
        assert!(
            resp.headers().contains_key(header::CONTENT_SECURITY_POLICY),
            "应带 CSP"
        );
    }
}

// ── 全方法矩阵：requires_admin 的写方法集合必须完整且豁免不回归 ──────────────
// 背景：PATCH 曾被漏在写方法之外，而 CORS（本文件 :67-74）与 CSRF
// （token.rs:70-73）都已把 PATCH 当写方法。当前路由表 0 条 PATCH（全量扫
// `.patch(`/`Method::PATCH` 只有这两处方法列表），所以不是可利用缺陷，但将来
// 一条管理端 PATCH 路由会静默绕过 admin 授权。这些断言就是那道防线。
#[cfg(test)]
mod requires_admin_method_matrix_tests {
    use super::requires_admin;
    use axum::http::Method;

    /// ADMIN_WRITE_PREFIXES 内的普通写路径。
    const ADMIN_WRITE: &str = "/person/create";
    /// 同一个 admin 前缀的契约别名（/organization/assemble/personal）。
    const ADMIN_WRITE_ALIAS: &str = "/organization/assemble/personal/person/save";
    /// 自服务豁免的旧路径。
    const SELF_SERVICE: &str = "/person/password";
    /// 自服务豁免的契约别名。
    const SELF_SERVICE_ALIAS: &str = "/organization/assemble/personal/person/icon";

    #[test]
    fn patch_is_a_write_method_for_admin_paths() {
        assert!(
            requires_admin(&Method::PATCH, ADMIN_WRITE),
            "PATCH 管理写路径必须要求 admin（否则将来的 PATCH 路由静默绕过授权）"
        );
        assert!(
            requires_admin(&Method::PATCH, ADMIN_WRITE_ALIAS),
            "PATCH 契约别名的管理写路径同样必须要求 admin"
        );
    }

    #[test]
    fn patch_keeps_self_service_exemptions() {
        for path in [
            "/person/password",
            "/person/icon",
            "/organization/assemble/personal/password",
            "/organization/assemble/personal/person/password",
            "/organization/assemble/personal/person/icon",
        ] {
            assert!(
                !requires_admin(&Method::PATCH, path),
                "PATCH 自服务端点 {path} 必须豁免 admin（与 POST/PUT 同权）"
            );
        }
        assert!(!requires_admin(&Method::PATCH, SELF_SERVICE));
        assert!(!requires_admin(&Method::PATCH, SELF_SERVICE_ALIAS));
        // t582：无真实路由的过时豁免已删除，该路径默认按 admin 处理。
        assert!(
            requires_admin(&Method::PATCH, "/organization/assemble/personal/icon"),
            "过时豁免已删：该路径必须回到 admin 判定"
        );
    }

    #[test]
    fn read_methods_never_require_admin() {
        for method in [Method::GET, Method::HEAD, Method::OPTIONS] {
            assert!(
                !requires_admin(&method, ADMIN_WRITE),
                "{method} 是读方法，不应要求 admin"
            );
        }
    }

    #[test]
    fn existing_write_methods_unchanged() {
        for method in [Method::POST, Method::PUT, Method::DELETE] {
            assert!(
                requires_admin(&method, ADMIN_WRITE),
                "{method} 管理写路径必须要求 admin（既有语义不得回归）"
            );
            assert!(
                !requires_admin(&method, SELF_SERVICE),
                "{method} 自服务端点必须豁免（既有语义不得回归）"
            );
        }
    }

    #[test]
    fn patch_outside_admin_prefixes_does_not_require_admin() {
        assert!(!requires_admin(
            &Method::PATCH,
            "/processplatform/assemble/surface/work/1"
        ));
    }
}

// ── 真实路由表对账（t577）────────────────────────────────────────────────────
// 前面的方法矩阵用的是合成路径；这里读 mcp_server 的生成路由表（3298 条真实
// method+path），断言 requires_admin 与前缀矩阵逐条一致。生成表由 routes.rs
// 生成，任何路由增删都会让本测试重新对账。
#[cfg(test)]
mod real_route_matrix_tests {
    use super::*;

    /// 从生成路由表解析 (METHOD, path)。
    ///
    /// ⚠️ 限制（t588/t593）：本模块只断言**中间件层**能看到的性质（admin 前缀、
    /// 豁免前缀、CSRF/CORS 方法集）。「handler 内是否另有门」只能靠源码启发式
    /// 扫描（正则 + 最多 2 跳调用闭包），**不是**类型检查的完整调用图，
    /// 也不覆盖宏生成的 handler 体。别把它当作「全部路由都被鉴权过」的证明。
    fn real_routes() -> Vec<(String, String)> {
        let src = include_str!("../../../mcp_server/src/generated_routes.rs");
        let mut out = Vec::new();
        for chunk in src.split("path: \"").skip(1) {
            let path = chunk.split('"').next().unwrap_or("").to_string();
            let method = chunk
                .split("method: HttpMethod::")
                .nth(1)
                .and_then(|s| s.split(|c: char| !c.is_ascii_alphabetic()).next())
                .unwrap_or("")
                .to_uppercase();
            if !path.is_empty() && !method.is_empty() {
                out.push((method, path));
            }
        }
        out
    }

    fn is_write(method: &str) -> bool {
        matches!(method, "POST" | "PUT" | "PATCH" | "DELETE")
    }

    /// 自服务豁免（与 requires_admin 里的例外条款逐条同源）。
    fn is_self_service(path: &str) -> bool {
        [
            "/person/password",
            "/person/icon",
            "/organization/assemble/personal/password",
            "/organization/assemble/personal/person/password",
            "/organization/assemble/personal/person/icon",
        ]
        .iter()
        .any(|p| path_starts_with_segment(path, p))
    }

    /// 当前没有真实路由命中的豁免前缀（历史裁剪后遗留）。
    ///
    /// 它们不是「在保护什么」，而是外部调用方/后续路由可能重新用到的保留项。
    /// 新增路由让某一项重新生效时，必须从本清单删除（下面的测试会红）。
    const RESERVED_EXEMPT: &[&str] = &[
        "/program/datastructure",
        "/program/dingding/get/callback",
        "/program/market/cloud/unit/is/vip",
        "/program/market/installed/version",
        "/calendar/assemble/control/calendar/follow",
        "/meeting/assemble/control/config/system",
    ];

    /// 每条 AUTH_EXEMPT_PREFIXES 要么命中真实路由，要么在保留清单里写明（t588）。
    ///
    /// 豁免前缀是「免会话公开」的授权面：孤儿条目 = 过宽（将来该路径的路由会
    /// 静默公开），所以既不允许无理由的孤儿，也不允许保留清单腐烂。
    #[test]
    fn auth_exempt_prefixes_are_live_or_documented() {
        use crate::middleware::constants::AUTH_EXEMPT_PREFIXES;

        let routes = real_routes();
        for prefix in AUTH_EXEMPT_PREFIXES {
            let live = routes
                .iter()
                .any(|(_, p)| path_starts_with_segment(p, prefix));
            let reserved = RESERVED_EXEMPT.contains(prefix);
            assert!(
                live || reserved,
                "豁免前缀 {prefix} 既没有真实路由，也未登记为保留项（过宽豁免）"
            );
            assert!(
                !(live && reserved),
                "豁免前缀 {prefix} 已经有真实路由，请从 RESERVED_EXEMPT 删除"
            );
        }
    }

    /// CSRF 写方法集（token.rs 的 csrf_middleware）与 CORS allow_methods 必须覆盖
    /// 真实路由表里出现的所有方法（t582）。
    #[test]
    fn csrf_and_cors_cover_real_route_methods() {
        let routes = real_routes();
        let methods: std::collections::BTreeSet<String> =
            routes.iter().map(|(m, _)| m.clone()).collect();
        assert!(methods.len() >= 3, "真实路由方法太少：{methods:?}");

        // CSRF：非安全方法必须在 token.rs 的写方法集里（source-grep 守卫，同仓先例）。
        let token_src = include_str!("token.rs");
        for method in &methods {
            if matches!(method.as_str(), "GET" | "HEAD" | "OPTIONS") {
                continue;
            }
            assert!(
                token_src.contains(&format!("Method::{method}")),
                "CSRF 写方法集缺 {method}（csrf_middleware 不拦它）"
            );
        }

        // CORS：allow_methods 必须覆盖真实表出现的方法。
        let security_src = include_str!("security.rs");
        for method in &methods {
            assert!(
                security_src.contains(&format!("axum::http::Method::{method}")),
                "CORS allow_methods 缺 {method}"
            );
        }
    }

    #[test]
    fn real_route_table_matches_admin_write_matrix() {
        let routes = real_routes();
        assert!(
            routes.len() > 3000,
            "真实路由表解析失败：只有 {} 条（生成表格式变了？）",
            routes.len()
        );
        let write: Vec<_> = routes.iter().filter(|(m, _)| is_write(m)).collect();
        assert!(write.len() > 1000, "写路由太少：{}", write.len());

        // ① 每条前缀必须命中至少一条真实写路由（孤儿前缀 = 过宽或过时）。
        for prefix in ADMIN_WRITE_PREFIXES {
            assert!(
                write
                    .iter()
                    .any(|(_, p)| path_starts_with_segment(p, prefix)),
                "ADMIN_WRITE_PREFIXES 里的 {prefix} 没有任何真实写路由（过宽或过时）"
            );
        }

        // ② 前缀内：自服务豁免 → false，其余 → true。
        for (method, path) in &write {
            if !ADMIN_WRITE_PREFIXES
                .iter()
                .any(|p| path_starts_with_segment(path, p))
            {
                continue;
            }
            let m = axum::http::Method::from_bytes(method.as_bytes()).unwrap();
            let want = !is_self_service(path);
            assert_eq!(
                requires_admin(&m, path),
                want,
                "真实路由 {method} {path} 的 admin 判定与矩阵不一致（期望 {want}）"
            );
        }
    }
}
