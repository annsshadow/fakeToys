// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::sync::OnceLock;
use std::time::Duration;

use axum::Router;
use deadpool_postgres::Pool;
use sea_orm::{ConnectOptions, Database, DatabaseConnection};

use crate::middleware::SecurityState;

/// 进程级环境变量测试的串行锁。
///
/// 为什么需要它：环境变量是全局状态，而 `db::dialect::dialect()` 背后的
/// `OnceLock` 全进程只初始化一次。两者叠加的后果是「哪个测试先跑」决定全局方言 ——
/// 实测过一次：`dialect` 的用例把 `DB_DIALECT` 设成 mysql 的瞬间，迁移运行器的
/// 测试正好初始化方言，于是 114 条 PG 迁移被改写成 MySQL 语法执行，
/// 报 `ERROR: syntax error at end of input`（看起来像迁移文件坏了）。
///
/// 约定：任何会 `set_var`/`remove_var` 的测试都先拿这把锁，
/// 尤其是**同时**依赖 `dialect()` 的测试（迁移运行器）。
pub static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// 空连接池：用于验证路由存在性（无 DB 时返回 500）。
///
/// C7/D-C7-c 起定义迁到 [`crate::db::mock_pool`]（它是「本地显式 mock 数据库」，
/// 不是测试替身）；这里保留 re-export，既有 `shared::testing::mock_pool` 引用不变。
pub use crate::db::mock_pool;

/// 空 Mock 数据库连接（sea_orm）：用于 *_core_entity 的 HTTP 臂测试。
/// 无 DB 环境下 handler 的 ORM 访问会得到 `DbErr`（→ 500），而不是在连接提取期
/// 就 500（B3 接线修复后，router 必须注入 Extension<DatabaseConnection>）。
/// 用 `connect_lazy(true)` 构建懒连接池，且指向**不可达**的 127.0.0.1:1（IPv4：
/// Windows 上 `localhost` 会走 ::1 导致连接超时而非立即拒绝，拖慢测试）：
/// 无论本机是否跑着 PG（5432 可能有测试库），查询都会 connection refused →
/// DbErr → AppError::Internal（500），测试结果与环境无关。
pub async fn mock_db() -> sea_orm::DatabaseConnection {
    let mut opt =
        sea_orm::ConnectOptions::new("postgres://oa4rust:password@127.0.0.1:1/oa4rust".to_string());
    opt.connect_lazy(true)
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(1))
        .sqlx_logging(false);
    sea_orm::Database::connect(opt)
        .await
        .expect("mock_db: 构建懒连接池不应失败（lazy 模式不实际建连）")
}

/// 连接到 PostgreSQL 的 deadpool_postgres::Pool，用于单元测试。
/// 默认使用 oa4rust 测试库（postgres://oa4rust:password@localhost:5432/oa4rust）。
/// 连接是延迟建立的——pool.get().await 时才实际建连。
/// 若 PG 不可达，pool 仍可构建，首次 get() 返回错误。
///
/// 支持通过 `DATABASE_URL` 环境变量覆盖连接目标（解析 host/port/user/password/dbname，
/// 任一缺失则回退到上面的默认值）。本地用非标准端口（如 Docker 15432）跑测试时，
/// 设 `DATABASE_URL=postgres://oa4rust:password@localhost:15432/oa4rust` 即可，
/// 不影响 CI（CI 不设该变量，回退 5432）。
pub fn test_pool() -> Pool {
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://oa4rust:password@localhost:5432/oa4rust".to_string());
    let url = url::Url::parse(&database_url).expect("invalid DATABASE_URL");
    let host = url.host_str().unwrap_or("localhost");
    let port = url.port().unwrap_or(5432);
    let user = if url.username().is_empty() {
        "oa4rust"
    } else {
        url.username()
    };
    let password = url.password().unwrap_or("password");
    let dbname = {
        let p = url.path().trim_start_matches('/');
        if p.is_empty() {
            "oa4rust"
        } else {
            p
        }
    };
    let mut cfg = deadpool_postgres::tokio_postgres::Config::new();
    cfg.host(host)
        .port(port)
        .user(user)
        .password(password)
        .dbname(dbname);
    let mgr = deadpool_postgres::Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
    Pool::builder(mgr).max_size(5).build().unwrap()
}

/// 连接探活超时（秒）：`is_db_available` 建连失败/超时的窗口。
/// 默认 2s（原行为）；慢 CI 可用 `DB_PROBE_TIMEOUT_SECS` 调大。
fn db_probe_timeout_secs() -> u64 {
    std::env::var("DB_PROBE_TIMEOUT_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2)
}

/// 探活超时文案：回显本次实际使用的窗口（t297：不得硬编码默认值）。
fn probe_timeout_message(secs: u64) -> String {
    format!("连接超时（{secs}s 内未建连）")
}

/// t276 DB 静默跳过治理：库不可用时的全局行为。
///
/// - `DB_REQUIRED=1` 且库不可用 → panic（报错说明 DATABASE_URL 与检查方式，不含口令）。
/// - 默认库不可用 → 打印一次可见 SKIP 日志（原因 + 检查方式，不含凭据），保持跳过。
///
/// 库可用时行为不变。
///
/// 可见性用进程级 OnceLock：每个测试二进制只打印一次，避免 408 处守卫刷屏。
static DB_SKIP_NOTIFIED: OnceLock<()> = OnceLock::new();

/// 默认库不可用：打印一次可见 SKIP（含原因与检查方式，不含凭据）。
fn db_unavailable_skip_notice(err: Option<String>) {
    DB_SKIP_NOTIFIED.get_or_init(|| {
        let detail = err.map(|e| format!("，原因：{e}")).unwrap_or_default();
        eprintln!(
            "[DB SKIP] PostgreSQL 不可用{detail}，需要真库的测试跳过（保持通过，非失败）。 \
             检查：export DATABASE_URL='postgres://<user>:<pass>@<host>:<port>/<db>' 后重试； \
             或在 job 级设 DB_REQUIRED=1 强制真库（不可用即测试失败）。"
        );
    });
}

/// 尝试用 test_pool 建立连接，超时 2s。
/// 成功返回 true，失败（连接超时、拒绝等）返回 false。
/// 用于集成测试的运行时 DATABASE_URL 守卫。
pub async fn is_db_available() -> bool {
    let pool = test_pool();
    let probe_err = match tokio::time::timeout(
        Duration::from_secs(db_probe_timeout_secs()),
        pool.get(),
    )
    .await
    {
        Ok(Ok(_)) => {
            return true;
        }
        Ok(Err(e)) => Some(e.to_string()),
        Err(_) => Some(probe_timeout_message(db_probe_timeout_secs())),
    };
    if std::env::var("DB_REQUIRED").is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true")) {
        let url = std::env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://oa4rust:password@localhost:5432/oa4rust".to_string());
        // 脱敏：只回显 user@host:port/db，不回显口令。
        let redacted = url::Url::parse(&url)
            .ok()
            .map(|u| {
                let host = u.host_str().unwrap_or("<no-host>");
                let port = u.port().unwrap_or(5432);
                let user = if u.username().is_empty() {
                    "oa4rust"
                } else {
                    u.username()
                };
                let db = u.path().trim_start_matches('/');
                let db = if db.is_empty() { "oa4rust" } else { db };
                format!("{user}@{host}:{port}/{db}")
            })
            .unwrap_or_else(|| "<无法解析 DATABASE_URL>".to_string());
        // 先打印 SKIP 行再 panic：日志里能看到「跳过 + 原因」，而不是只看到 panic 栈。
        db_unavailable_skip_notice(probe_err.clone());
        panic!(
            "[DB REQUIRED] 真库不可用（{redacted}）而 DB_REQUIRED=1：连接失败{err}。 \
             本地：export DATABASE_URL='postgres://<user>:<pass>@<host>:<port>/<db>'； \
             CI：确认 postgres service 已起且迁移已跑。",
            err = probe_err.map(|e| format!("，{e}")).unwrap_or_default()
        );
    }
    db_unavailable_skip_notice(probe_err);
    false
}

/// 并发安全的夹具人：幂等 upsert 一个 `auth_person` 行（pid=uid=person_unique 亦可分开传）。
///
/// # 为什么需要重试（2026-10-25 R4 首修于 `personal` crate；2026-10-26 第三轮
/// # FX-1 抬升为 shared 公共助手并迁移全仓 18 处同型夹具）
///
/// `auth_person` 的 `id` 与 `unique_id` **各有一个唯一索引**，而 `ON CONFLICT`
/// 只能指定**一个**仲裁索引（PostgreSQL 不支持一条 INSERT 带多个 ON CONFLICT
/// 子句）。两个测试并发插同一行（同 id、同 unique_id）时，PostgreSQL 可能先在
/// `unique_id` 索引上判冲突——那不是仲裁索引，于是直接 E23505，把其中一个测试
/// 随机打红：
///
///   duplicate key value violates unique constraint "auth_person_unique_id_key"
///
/// 修法：先 DELETE「同 unique_id 但不同 id」的残留（ON CONFLICT (id) 覆盖不到
/// 的那类），再 `ON CONFLICT (id) DO UPDATE`；重试时对方已提交、残留可见，
/// 第二次必然走 UPDATE 分支。三次仍失败才 panic——说明不是竞态而是真数据问题。
pub async fn upsert_fixture_person(
    client: &deadpool_postgres::Client,
    pid: &str,
    uid: &str,
    name: &str,
) {
    for attempt in 0..3 {
        // 清「同 unique_id 但不同 id」的残留：ON CONFLICT (id) 覆盖不到
        client
            .execute(
                "DELETE FROM auth_person WHERE unique_id = $1 AND id <> $2",
                &[&uid, &pid],
            )
            .await
            .unwrap();
        let res = client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) \
                 VALUES ($1, $2, $3, 'u2-test-noop') \
                 ON CONFLICT (id) DO UPDATE SET unique_id = EXCLUDED.unique_id",
                &[&pid, &uid, &name],
            )
            .await;
        match res {
            Ok(_) => return,
            Err(e) if is_unique_violation(&e) && attempt < 2 => continue,
            Err(e) => panic!("夹具 upsert_fixture_person 失败（{pid} / {uid}）：{e}"),
        }
    }
}

/// 这个错误是不是唯一键冲突（SQLSTATE 23505）。
/// 判据形态与 R4 在 `personal` crate 落地的版本逐字一致（两处实现同族同理）。
pub fn is_unique_violation(e: &deadpool_postgres::tokio_postgres::Error) -> bool {
    e.code() == Some(&deadpool_postgres::tokio_postgres::error::SqlState::UNIQUE_VIOLATION)
}

/// 连接到 PostgreSQL 的 sea_orm::DatabaseConnection，
/// 用于 Extension<DatabaseConnection> 类型的 handler 测试。
/// 若 PG 不可达，返回 Err。
///
/// 与 [`test_pool`] 一致，支持 `DATABASE_URL` 覆盖连接目标（缺省回退默认 5432 库）。
pub async fn test_sea_orm_pool() -> Result<DatabaseConnection, String> {
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://oa4rust:password@localhost:5432/oa4rust".to_string());
    let mut options = ConnectOptions::new(database_url);
    options.max_connections(5).sqlx_logging(false);
    Database::connect(options).await.map_err(|e| e.to_string())
}

/// 构造测试用会话（固定 token、person_unique 自定义），用于 handler 级安全
/// 门禁回归（无 DB 时 is_admin fail-closed，非 admin 会话断言 403）。
/// 各 crate security_gate_tests 统一入口，避免重复构造 Session 字面量。
pub fn test_session(person_unique: &str) -> crate::session::Session {
    use chrono::NaiveDateTime;
    crate::session::Session {
        token: "test-token".to_string(),
        person_unique: person_unique.to_string(),
        created_at: NaiveDateTime::parse_from_str("1970-01-01 00:00:00", "%Y-%m-%d %H:%M:%S")
            .unwrap(),
        expires_at: NaiveDateTime::parse_from_str("1970-01-01 01:00:00", "%Y-%m-%d %H:%M:%S")
            .unwrap(),
    }
}

pub fn test_app_with(state: SecurityState, pool: Pool) -> Router {
    use axum::middleware;
    use axum::routing::{get, post};
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/unit/list", get(|| async { "ok" }))
        .route("/authentication/login", post(|| async { "ok" }))
        .route("/reset", post(|| async { "ok" }))
        .route("/person", post(|| async { "ok" }))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            crate::middleware::authorize_middleware,
        ))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            crate::middleware::auth_middleware,
        ))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            crate::middleware::rate_limit_middleware,
        ))
        .layer(middleware::from_fn(
            crate::middleware::security_headers_middleware,
        ))
        .layer(middleware::from_fn(crate::middleware::trace_middleware))
        .layer(axum::extract::Extension(pool))
}

pub async fn send(
    app: &Router,
    method: axum::http::Method,
    uri: &str,
    token: Option<&str>,
    xff: Option<&str>,
) -> axum::http::StatusCode {
    use axum::body::Body;
    use axum::http::{header, Request};
    use tower::ServiceExt;

    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    if let Some(token) = token {
        req.headers_mut().insert(
            header::AUTHORIZATION,
            format!("Bearer {}", token).parse().unwrap(),
        );
    }
    if let Some(xff) = xff {
        req.headers_mut()
            .insert("x-forwarded-for", xff.parse().unwrap());
    }
    app.clone().oneshot(req).await.unwrap().status()
}

pub async fn send_request(
    app: &Router,
    method: axum::http::Method,
    uri: &str,
    body: Option<serde_json::Value>,
    token: Option<&str>,
    xff: Option<&str>,
) -> (axum::http::StatusCode, serde_json::Value) {
    use axum::body::Body;
    use axum::http::{header, Request};
    use tower::ServiceExt;

    let mut req = Request::builder().method(method).uri(uri);
    if let Some(_body) = &body {
        req = req.header(header::CONTENT_TYPE, "application/json");
    }
    let mut req = if let Some(body) = body {
        req.body(Body::from(serde_json::to_vec(&body).unwrap()))
            .unwrap()
    } else {
        req.body(Body::empty()).unwrap()
    };
    if let Some(token) = token {
        req.headers_mut().insert(
            header::AUTHORIZATION,
            format!("Bearer {}", token).parse().unwrap(),
        );
    }
    if let Some(xff) = xff {
        req.headers_mut()
            .insert("x-forwarded-for", xff.parse().unwrap());
    }
    let response = app.clone().oneshot(req).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 4096)
        .await
        .unwrap();
    let json: serde_json::Value =
        serde_json::from_slice(&bytes).unwrap_or(serde_json::json!({"error": "invalid json"}));
    (status, json)
}

/// 指向不可达端口的失败池（错误注入专用）：`get()` 因连接被拒**立即**返回 Err，
/// 用于覆盖各数据访问函数的 `pool.get().await.map_err(...)` 错误臂——
/// 健康池永远走不到那些分支，而这恰恰是「数据库连不上时调用方必须显式失败」的契约。
pub fn failing_pool() -> Pool {
    let mut cfg = deadpool_postgres::tokio_postgres::Config::new();
    cfg.host("127.0.0.1")
        .port(1)
        .user("cov")
        .password("cov")
        .dbname("cov");
    let mgr = deadpool_postgres::Manager::new(cfg, deadpool_postgres::tokio_postgres::NoTls);
    Pool::builder(mgr).max_size(1).build().unwrap()
}
#[cfg(test)]
mod e2e_chain_tests {
    use super::*;
    use crate::middleware::security::SecurityState;

    // ── 2026-10-29 覆盖率轮：test_app_with/send 驱动真实 auth 中间件链 ──
    // 全内存（SessionManager::new 无池、失败池仅占位）：确定性、无 DB 依赖。
    #[tokio::test]
    async fn test_app_drives_the_auth_chain_end_to_end() {
        let state = SecurityState {
            session_manager: crate::session::SessionManager::new(),
            rate_limiter: crate::rate_limit::RateLimiter::new(),
            pool: crate::testing::failing_pool(),
        };
        // 在 state 的会话管理器里建一个真实内存会话（create_session 内部走
        // check_token_threshold/persist 的无池降级路径——一并被覆盖）
        state
            .session_manager
            .create_session("cov-e2e".to_string(), "cov-e2e-tok".to_string())
            .await
            .unwrap();
        let app = test_app_with(state, crate::testing::failing_pool());
        // test_session 助手（固定 token/person）此前从未被本 crate 调用
        let s = crate::testing::test_session("cov-e2e");
        assert_eq!(s.token, "test-token");

        // ① /health：豁免 ∧ 注册表 Public → 匿名放行
        assert_eq!(
            send(&app, axum::http::Method::GET, "/health", None, None).await,
            axum::http::StatusCode::OK
        );
        // ② 受保护路由无凭据 → 401（auth_middleware 的 extract 失败臂）
        assert_eq!(
            send(&app, axum::http::Method::GET, "/unit/list", None, None).await,
            axum::http::StatusCode::UNAUTHORIZED
        );
        // ③ 空白 Bearer → 401（空 token 臂）
        assert_eq!(
            send(&app, axum::http::Method::GET, "/unit/list", Some(""), None).await,
            axum::http::StatusCode::UNAUTHORIZED
        );
        // ④ 伪造 token → 401（validate_session 未命中臂）
        assert_eq!(
            send(
                &app,
                axum::http::Method::GET,
                "/unit/list",
                Some("forged"),
                None
            )
            .await,
            axum::http::StatusCode::UNAUTHORIZED
        );
        // ⑤ 真实会话 → 认证通过、注册表 Public 放行 → 200（含 xff 头注入分支）
        assert_eq!(
            send(
                &app,
                axum::http::Method::GET,
                "/unit/list",
                Some("cov-e2e-tok"),
                Some("203.0.113.9")
            )
            .await,
            axum::http::StatusCode::OK
        );
        // ⑥ 登录路由：豁免 ∧ Public → 匿名 200
        assert_eq!(
            send(
                &app,
                axum::http::Method::POST,
                "/authentication/login",
                None,
                None
            )
            .await,
            axum::http::StatusCode::OK
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)] // 改的就是进程级 env，整个用例期间必须独占
    async fn login_route_is_rate_limited_per_configured_threshold() {
        // 显式设阈值：第 4 次起必须 429（环境变量每次调用都读，测试内设置即可生效）
        let _env_guard = crate::testing::ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        unsafe {
            std::env::set_var("OA4RUST_AUTH_RATE_LIMIT", "3");
        }
        let state = SecurityState {
            session_manager: crate::session::SessionManager::new(),
            rate_limiter: crate::rate_limit::RateLimiter::new(),
            pool: crate::testing::failing_pool(),
        };
        let app = test_app_with(state, crate::testing::failing_pool());
        let mut saw_429 = false;
        for _ in 0..8 {
            let status = send(
                &app,
                axum::http::Method::POST,
                "/authentication/login",
                None,
                None,
            )
            .await;
            if status == axum::http::StatusCode::TOO_MANY_REQUESTS {
                saw_429 = true;
                break;
            }
        }
        unsafe {
            std::env::remove_var("OA4RUST_AUTH_RATE_LIMIT");
        }
        assert!(saw_429, "超过阈值后登录必须 429");
        unsafe {
            std::env::remove_var("OA4RUST_AUTH_RATE_LIMIT");
        }
    }
}

// ── 2026-10-30 第八轮：mock 基建自身覆盖 ────────────────────────────────
// `mock_pool()` / `mock_db()` 主要被其他 crate 作为 dev-dependency 使用，shared
// 自身测试从未调用，导致 testing.rs 的行覆盖率长期偏低。补最小用例：它们
// 都是懒连接，无 DB 环境也能构建成功（首次 get/query 才尝试连接）。
#[cfg(test)]
mod mock_infra_tests {
    use super::*;
    use crate::ControlClient;

    #[test]
    fn mock_pool_builds_without_connecting() {
        let _ = mock_pool();
    }

    #[tokio::test]
    async fn mock_db_builds_lazy_connection_without_connecting() {
        let _ = mock_db().await;
    }

    /// t276 RED①：DB_REQUIRED=1 且库不可用 → is_db_available 必须 panic（fail loud，不静默跳过）。
    /// 用 127.0.0.1:1（不可达）+ 1s 探活，确定性失败。
    ///
    /// t297 修正：原版 `#[should_panic]` 在 panic 后不会执行清理，`DB_REQUIRED=1`
    /// 与不可达 DATABASE_URL 会永久残留在进程环境里，让并发运行的不加锁用例
    /// （如 is_unique_violation_…）随机跟着 panic。改为在探测线程里捕获 panic、
    /// 先恢复环境再断言 panic 信息，语义不变且不再污染其它用例。
    #[test]
    fn db_required_makes_unavailable_db_fail() {
        let _env_guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prior_url = std::env::var("DATABASE_URL").ok();
        unsafe {
            // 显式指向不可达地址，不依赖进程环境里恰好存在/不存在的真库。
            std::env::set_var(
                "DATABASE_URL",
                "postgres://oa4rust:password@127.0.0.1:1/oa4rust",
            );
            std::env::set_var("DB_REQUIRED", "1");
            std::env::set_var("DB_PROBE_TIMEOUT_SECS", "1");
        }
        let joined = std::thread::spawn(|| {
            tokio::runtime::Runtime::new()
                .expect("tokio runtime")
                .block_on(is_db_available())
        })
        .join();
        unsafe {
            std::env::remove_var("DB_REQUIRED");
            std::env::remove_var("DB_PROBE_TIMEOUT_SECS");
            match prior_url {
                Some(url) => std::env::set_var("DATABASE_URL", url),
                None => std::env::remove_var("DATABASE_URL"),
            }
        }
        let payload = joined.expect_err("DB_REQUIRED=1 且库不可用时必须 panic（fail loud）");
        let msg = payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .unwrap_or("");
        assert!(
            msg.contains("DB REQUIRED"),
            "panic 信息必须含 [DB REQUIRED]：{msg}"
        );
        assert!(
            !msg.contains("t297-sentinel-secret"),
            "panic 信息不得回显口令：{msg}"
        );
    }

    /// t276 RED②：默认（无 DB_REQUIRED）库不可用 → is_db_available 返回 false 不 panic，
    /// 且打印一次可见 SKIP（日志含 SKIP 与原因，不含口令）。
    /// t297 修正：原版只断言返回值，把打印整段删掉仍通过（弱 RED）。同进程无法捕获
    /// `eprintln!`，故改为拉起本测试二进制的子进程，断言其 stderr 恰好出现一次
    /// `[DB SKIP]`（同时覆盖 OnceLock 只打印一次的语义）且不含口令。
    #[test]
    fn db_skip_is_visible_without_secret() {
        let exe = std::env::current_exe().expect("测试二进制路径");
        let out = std::process::Command::new(exe)
            .args(["db_skip_notice_child", "--nocapture", "--test-threads=1"])
            .env("OA4RUST_DB_SKIP_CHILD", "1")
            .output()
            .expect("拉起子进程测试二进制");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "子进程用例应通过；stderr:\n{stderr}");
        assert_eq!(
            stderr.matches("[DB SKIP]").count(),
            1,
            "两次探测只允许打印一次 [DB SKIP]（OnceLock），且必须真实出现在 stderr；stderr:\n{stderr}"
        );
        assert!(
            !stderr.contains("t297-sentinel-secret"),
            "SKIP 日志不得回显口令；stderr:\n{stderr}"
        );
    }

    /// RED② 子进程臂：仅当父用例设置 OA4RUST_DB_SKIP_CHILD 时执行；在不可达库上
    /// 连续探测两次 → 第一次打印 `[DB SKIP]`，第二次静默（进程级 OnceLock）。
    #[tokio::test]
    async fn db_skip_notice_child() {
        if std::env::var("OA4RUST_DB_SKIP_CHILD").is_err() {
            return; // 父进程全量运行时是空操作
        }
        unsafe {
            std::env::set_var(
                "DATABASE_URL",
                "postgres://oa4rust:t297-sentinel-secret@127.0.0.1:1/oa4rust",
            );
            std::env::remove_var("DB_REQUIRED");
            std::env::set_var("DB_PROBE_TIMEOUT_SECS", "1");
        }
        assert!(!is_db_available().await, "127.0.0.1:1 必须不可达");
        assert!(!is_db_available().await, "第二次探测结果不变");
    }

    /// t276 RED③：库可达（CI 真库）且无 DB_REQUIRED → is_db_available 返回 true。
    /// t297 修正：原版无库时提前 return，任何实现下都通过（弱 RED）。改为：
    /// 有库 → 无 DB_REQUIRED 时为 true，且 DB_REQUIRED=1 时不得误 panic；
    /// 无库 → DB_REQUIRED=1 的强制模式必须 panic（fail loud），静默返回 false 视为失败。
    /// 用 ENV_LOCK 串行化：环境变量是进程全局状态，必须独占整个用例。
    #[test]
    fn db_available_passes_without_required() {
        let _env_guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        unsafe {
            std::env::remove_var("DB_REQUIRED");
            std::env::remove_var("DB_PROBE_TIMEOUT_SECS");
        }
        if rt.block_on(is_db_available()) {
            unsafe { std::env::set_var("DB_REQUIRED", "1") };
            assert!(
                rt.block_on(is_db_available()),
                "有库且 DB_REQUIRED=1 时必须可用（不得误 panic）"
            );
        } else {
            unsafe {
                std::env::set_var("DB_REQUIRED", "1");
                std::env::set_var("DB_PROBE_TIMEOUT_SECS", "1");
            }
            let joined = std::thread::spawn(|| {
                tokio::runtime::Runtime::new()
                    .expect("tokio runtime")
                    .block_on(is_db_available())
            })
            .join();
            assert!(
                joined.is_err(),
                "无库且 DB_REQUIRED=1 时必须 panic（fail loud），不得静默返回 false"
            );
        }
        unsafe {
            std::env::remove_var("DB_REQUIRED");
            std::env::remove_var("DB_PROBE_TIMEOUT_SECS");
        }
    }

    /// t297 RED：超时文案必须回显本次实际配置的探活窗口，不得硬编码默认值。
    #[test]
    fn probe_timeout_message_uses_configured_value() {
        let _env_guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe { std::env::set_var("DB_PROBE_TIMEOUT_SECS", "7") };
        let msg = probe_timeout_message(db_probe_timeout_secs());
        unsafe { std::env::remove_var("DB_PROBE_TIMEOUT_SECS") };
        assert!(msg.contains("7s"), "超时文案必须用实际配置值：{msg}");
        assert!(!msg.contains("2s"), "不得硬编码默认值：{msg}");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)] // ENV_LOCK 与 t297 的环境用例串行：DB_REQUIRED/DATABASE_URL 是进程级状态
    async fn upsert_fixture_person_is_idempotent_and_detects_violation() {
        let _env_guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // 真库臂：upsert_fixture_person 与 is_unique_violation 主要被其他 crate
        // 使用，shared 自身从不调用 → 补幂等 + 唯一冲突检测路径。
        if !is_db_available().await {
            eprintln!("SKIP: no database available");
            return;
        }
        let pool = test_pool();
        let client = pool.get().await.expect("获取 client");
        let pid = format!("fixture-{}", uuid::Uuid::new_v4());
        let uid = format!("fixture-uid-{}", uuid::Uuid::new_v4());

        // 首次插入 + 幂等重复插入（同 id 走 ON CONFLICT DO UPDATE）。
        upsert_fixture_person(&client, &pid, &uid, "Fixture Person").await;
        upsert_fixture_person(&client, &pid, &uid, "Fixture Person 2").await;

        // 用相同 id 不同 unique_id 直接插入 → 主键冲突 23505，is_unique_violation 必须识别。
        let conflict = client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) \
                 VALUES ($1, $2, 'other', 'x')",
                &[&pid, &"other-uid"],
            )
            .await
            .expect_err("同 id 重复插入必须主键冲突");
        assert!(
            is_unique_violation(&conflict),
            "23505 应被识别为唯一冲突，实际: {:?}",
            conflict.code()
        );

        // 清理。
        client
            .execute("DELETE FROM auth_person WHERE id = $1", &[&pid])
            .await
            .expect("清理夹具");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)] // 同上：与 t297 的环境用例串行
    async fn is_unique_violation_rejects_non_conflict_errors() {
        let _env_guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // 反向：非唯一冲突错误（如 42P01 undefined_table）必须返回 false，
        // 防止把「表不存在/连接失败」误判成可重试的冲突。
        if !is_db_available().await {
            eprintln!("SKIP: no database available");
            return;
        }
        let pool = test_pool();
        let client = pool.get().await.expect("获取 client");
        let err = client
            .execute("SELECT * FROM definitely_not_a_table_oa4rust", &[])
            .await
            .expect_err("非法 SQL 必须报错");
        assert!(
            !is_unique_violation(&err),
            "非唯一冲突错误不应识别为冲突，实际 code: {:?}",
            err.code()
        );
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)] // 同上：与 t297 的环境用例串行
    async fn upsert_fixture_person_cleans_same_uid_collision() {
        let _env_guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // upsert_fixture_person 的「清同 unique_id 残留」分支：先插入同
        // unique_id 不同 id 的脏行，upsert 后残留必须被删掉（否则后续
        // 唯一索引冲突无法收敛）。
        if !is_db_available().await {
            eprintln!("SKIP: no database available");
            return;
        }
        let pool = test_pool();
        let client = pool.get().await.expect("获取 client");
        let pid = format!("fixture-{}", uuid::Uuid::new_v4());
        let uid = format!("fixture-uid-{}", uuid::Uuid::new_v4());
        let rogue_id = format!("fixture-rogue-{}", uuid::Uuid::new_v4());
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash) \
                 VALUES ($1, $2, 'rogue', 'x')",
                &[&rogue_id, &uid],
            )
            .await
            .expect("插入残留行");
        upsert_fixture_person(&client, &pid, &uid, "Fixture Person").await;
        let rogue_exists: bool = client
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM auth_person WHERE id = $1)",
                &[&rogue_id],
            )
            .await
            .expect("查询残留")
            .get(0);
        assert!(!rogue_exists, "同 unique_id 的残留行应被清理");
        client
            .execute("DELETE FROM auth_person WHERE id = $1", &[&pid])
            .await
            .expect("清理夹具");
    }

    #[tokio::test]
    #[allow(clippy::await_holding_lock)] // 同上：与 t297 的环境用例串行
    async fn control_client_object_and_rowget_real_pool_impls() {
        let _env_guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // lib.rs 的 `ControlClient for deadpool_postgres::Object` 与
        // `RowGet for tokio_postgres::Row` 是真库实现，之前只被下游 crate 的
        // 真库测试覆盖、shared 自身从不直接调用 → 补全 8 个方法的覆盖。
        if !is_db_available().await {
            eprintln!("SKIP: no database available");
            return;
        }
        let pool = test_pool();
        let client = pool.get().await.expect("获取 client");
        let arc: std::sync::Arc<dyn ControlClient> = std::sync::Arc::new(client);

        let rows = arc
            .ctrl_query(
                "SELECT 1::int4 AS id, 'x'::text AS name, true AS flag, 1000000000::int8 AS big",
                &[],
            )
            .await
            .expect("ctrl_query");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].get_i32("id"), 1);
        assert_eq!(rows[0].get_str("name"), "x");
        assert!(rows[0].get_bool("flag"), "flag 列应为 true");
        assert_eq!(rows[0].get_i64("big"), 1_000_000_000);

        let one = arc
            .ctrl_query_one("SELECT 1::int4 AS id", &[])
            .await
            .expect("ctrl_query_one");
        assert_eq!(one.get_i32("id"), 1);

        let opt = arc
            .ctrl_query_opt("SELECT 1::int4 AS id", &[])
            .await
            .expect("ctrl_query_opt");
        assert!(opt.is_some());

        // 临时表随连接关闭自动消失；execute 对 DDL 返回 0、对 INSERT 返回行数。
        arc.ctrl_execute("CREATE TEMP TABLE _cov_ctrl (id int)", &[])
            .await
            .expect("create temp");
        let n = arc
            .ctrl_execute("INSERT INTO _cov_ctrl VALUES (1)", &[])
            .await
            .expect("insert");
        assert_eq!(n, 1);
    }
}
