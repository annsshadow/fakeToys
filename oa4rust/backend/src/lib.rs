// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::Router;
use shared::rate_limit::RateLimiter;
use shared::session::SessionManager;
use shared::Pool;

pub use ai;
pub use ai_assemble_control;
pub use attendance;
pub use attendance_assemble_control;
pub use auth;
pub use base;
pub use bbs;
pub use bbs_assemble_control;
pub use calendar;
pub use calendar_assemble_control;
pub use cms_assemble_control;
pub use cms_core_entity;
pub use cms_core_express;
pub use component;
pub use component_assemble_control;
pub use console;
pub use control;
pub use correlation;
pub use correlation_core_express;
pub use correlation_service_processing;
pub use file;
pub use file_assemble_control;
pub use general;
pub use general_assemble_control;
pub use hotpic;
pub use hotpic_assemble_control;
pub use jpush;
pub use jpush_assemble_control;
pub use meeting;
pub use meeting_assemble_control;
pub use message;
pub use message_assemble_communicate;
pub use mind;
pub use mind_assemble_control;
pub use organization_assemble_express;
pub use organization_core_entity;
pub use organization_core_express;
pub use personal;
pub use portal;
pub use portal_assemble_designer;
pub use portal_assemble_surface;
pub use processplatform_assemble_bam;
pub use processplatform_assemble_designer;
pub use processplatform_assemble_surface;
pub use processplatform_core_entity;
pub use processplatform_core_express;
pub use processplatform_service_processing;
pub use program_center;
pub use program_center_core_entity;
pub use program_init;
pub use query_assemble_designer;
pub use query_assemble_surface;
pub use query_core_entity;
pub use query_core_express;
pub use query_service;
pub use realtime;
pub use search;

pub async fn create_app(
    pool: Pool,
    session_manager: SessionManager,
    rate_limiter: RateLimiter,
) -> anyhow::Result<Router> {
    // B3：*_core_entity 的 handler 用 sea_orm ORM 访问库，需要独立的
    // DatabaseConnection（与 deadpool 池同源，sizing/TLS 见 create_sea_orm_pool）。
    let sea_orm_pool = shared::db::create_sea_orm_pool().await?;
    create_app_with_sea_orm(pool, sea_orm_pool, session_manager, rate_limiter).await
}

/// 与 [`create_app`] 相同，但由调用方显式提供 SeaORM 连接。
///
/// 生产路径由 `create_app` 从环境变量构建（两个连接同源）；测试路径需要在
/// 一次性测试库上跑，而环境变量指向的是开发库，因此必须能注入同库连接。
pub async fn create_app_with_sea_orm(
    pool: Pool,
    sea_orm_pool: sea_orm::DatabaseConnection,
    session_manager: SessionManager,
    rate_limiter: RateLimiter,
) -> anyhow::Result<Router> {
    let auth_config = shared::config::AuthConfig::from_env()?;
    let public_origin = auth_config.public_origin.clone();
    let mut session_manager = session_manager;
    session_manager.auth_config = auth_config.clone();
    let security_state = shared::middleware::SecurityState {
        session_manager: session_manager.clone(),
        rate_limiter: rate_limiter.clone(),
        pool: pool.clone(),
    };

    let app = Router::new()
        .merge(shared::router::router(pool.clone()))
        .merge(auth::router(
            pool.clone(),
            rate_limiter.clone(),
            session_manager.clone(),
        ))
        .merge(personal::router(pool.clone(), session_manager.clone()))
        // 2026-10-24 补挂：以下 4 个 crate 的 router 早已实现且被前端实际调用，
        // 但从未 merge 进 create_app（生产全 404，契约 fixture 只校验 crate 内
        // .route() 字面量、不校验挂载，故测试全绿也没发现）。路由冲突预演零重叠。
        // 守卫测试见 tests/mount_coverage_guard.rs。
        // 注意 empower 的 router 函数在 router 模块内（crate 根无同名 fn），
        // 故走模块路径。
        .merge(empower::router::router(
            pool.clone(),
            session_manager.clone(),
        ))
        .merge(organization_assemble_personal::router(pool.clone()))
        .merge(organization_assemble_authentication::router(pool.clone()))
        .merge(base_core_project::router(pool.clone()))
        .merge(cms_control::cms_control_router(pool.clone()))
        .merge(control::control_router(pool.clone()))
        .merge(personal_extend::personal_extend_router(
            pool.clone(),
            session_manager,
        ))
        .merge(program_init::program_init_router(pool.clone()))
        .merge(express::router(pool.clone()))
        .merge(message::router(pool.clone()))
        .merge(portal::router(pool.clone()))
        .merge(bbs::router(pool.clone()))
        .merge(calendar::router(pool.clone()))
        .merge(component::router(pool.clone()))
        .merge(file::router(pool.clone()))
        .merge(ai::router(pool.clone()))
        .merge(attendance::router(pool.clone()))
        .merge(correlation::router(pool.clone()))
        .merge(general::router(pool.clone()))
        .merge(hotpic::router(pool.clone()))
        .merge(jpush::router(pool.clone()))
        .merge(meeting::router(pool.clone()))
        .merge(mind::router(pool.clone()))
        .merge(cms_express::router(pool.clone(), sea_orm_pool.clone()))
        .merge(cms_assemble_control::router(pool.clone()))
        .merge(process_express::router(pool.clone()))
        // O9：query_express 需要 sea_orm DatabaseConnection（此前错传 deadpool
        // Pool 且 router 内不注入，/api/query/create|list 生产恒定 500）
        .merge(query_express::router(sea_orm_pool.clone()))
        .merge(process_designer::router(pool.clone()))
        .merge(program_center::router(pool.clone()))
        .merge(base::router(pool.clone()))
        .merge(query_service::router(pool.clone()))
        .merge(process_bam::router(pool.clone()))
        .merge(process_surface::router(pool.clone()))
        .merge(file_assemble_control::router(pool.clone()))
        .merge(ai_assemble_control::router(pool.clone()))
        .merge(hotpic_assemble_control::router(pool.clone()))
        .merge(organization_assemble_express::router(pool.clone()))
        .merge(organization_assemble_control::router(pool.clone()))
        .merge(mind_assemble_control::router(pool.clone()))
        .merge(attendance_assemble_control::router(pool.clone()))
        .merge(general_assemble_control::router(pool.clone()))
        .merge(meeting_assemble_control::router(pool.clone()))
        .merge(message_assemble_communicate::router(pool.clone()))
        .merge(portal_assemble_designer::router(pool.clone()))
        .merge(correlation_service_processing::router(pool.clone()))
        .merge(portal_assemble_surface::router(pool.clone()))
        .merge(processplatform_service_processing::router(pool.clone()))
        .merge(bbs_assemble_control::router(pool.clone()))
        .merge(calendar_assemble_control::router(pool.clone()))
        .merge(component_assemble_control::router(pool.clone()))
        .merge(jpush_assemble_control::router(pool.clone()))
        .merge(processplatform_core_entity::router(sea_orm_pool.clone()))
        .merge(portal_core_entity::router(sea_orm_pool.clone()))
        .merge(program_center_core_entity::router(pool.clone()))
        .merge(processplatform_core_express::router(pool.clone()))
        .merge(query_core_entity::router(pool.clone()))
        .merge(general_core_entity::router(sea_orm_pool.clone()))
        .merge(organization_core_entity::router(sea_orm_pool.clone()))
        .merge(cms_core_entity::router(sea_orm_pool.clone(), pool.clone()))
        .merge(query_assemble_designer::router(pool.clone()))
        .merge(query_assemble_surface::router(pool.clone()))
        .merge(search::router(pool.clone()))
        .merge(console::router(pool.clone()))
        .merge(processplatform_assemble_surface::router(pool.clone()))
        .merge(bbs_core_entity::router(sea_orm_pool.clone()))
        .merge(calendar_core_entity::router(sea_orm_pool.clone()))
        .merge(component_core_entity::router(pool.clone()))
        .merge(file_core_entity::router(sea_orm_pool.clone()))
        .merge(ai_core_entity::router(sea_orm_pool.clone()))
        .merge(attendance_core_entity::router(sea_orm_pool.clone()))
        .merge(cms_core_express::router(pool.clone()))
        .merge(correlation_core_entity::router(sea_orm_pool.clone()))
        .merge(correlation_core_express::router(pool.clone()))
        .merge(hotpic_core_entity::router(sea_orm_pool.clone()))
        .merge(jpush_core_entity::router(sea_orm_pool.clone()))
        .merge(meeting_core_entity::router(
            sea_orm_pool.clone(),
            pool.clone(),
        ))
        .merge(message_core_entity::router(sea_orm_pool.clone()))
        .merge(mind_core_entity::router(sea_orm_pool.clone()))
        .merge(organization_core_express::router(pool.clone()))
        .merge(processplatform_assemble_bam::router(pool.clone()))
        .merge(processplatform_assemble_designer::router(pool.clone()))
        .merge(query_core_express::router(pool.clone()))
        .merge(query_service_processing::router(pool.clone()))
        // P5：IM 实时协议 WebSocket（realtime crate，自带 RealtimeManager state）
        .merge(realtime::ws_route());

    // R11：handler panic 收敛成 500 信封。放在超时层**内层**：
    // 先捕获 panic，再让超时/安全/审计层看到的是一个正常响应。
    let app = shared::panic_guard::apply_panic_guard(app);

    // R5：全局请求超时。放在路由层内层（后续安全/审计层继续包在外面），
    // 保证卡住的 handler 与拿不到连接的时刻都有上界；SSE 只受响应头时限约束，
    // 流式 body 不会被截断（见 shared::middleware::timeout 的用例）。
    // 默认 30s，REQUEST_TIMEOUT_SECONDS=0 关闭。
    let app = shared::middleware::apply_request_timeout(
        app,
        shared::middleware::request_timeout_from_env()?,
    );

    let app = app
        .layer(axum::middleware::from_fn_with_state(
            security_state.clone(),
            shared::middleware::authorize_middleware,
        ))
        .layer(axum::middleware::from_fn_with_state(
            security_state.clone(),
            shared::middleware::auth_middleware,
        ))
        .layer(axum::middleware::from_fn_with_state(
            security_state.clone(),
            shared::middleware::csrf_middleware,
        ))
        .layer(axum::middleware::from_fn_with_state(
            security_state.clone(),
            shared::middleware::rate_limit_middleware,
        ))
        .layer(shared::middleware::cors_middleware_for_origin(
            &public_origin,
        ))
        .layer(axum::middleware::from_fn(
            shared::middleware::security_headers_middleware,
        ))
        .layer(axum::middleware::from_fn(
            shared::middleware::trace_middleware,
        ));

    // R24：全局请求体上限。放在最外层：已知 Content-Length 超限时在任何
    // handler / 中间件之前直接 413，chunked 也在流层面截断。提取器口径
    // 同步到同一个上限（默认 2 MiB，与 axum 隐式默认一致）。
    let app = shared::middleware::apply_body_limit_from_env(app)?;

    Ok(app)
}

#[cfg(test)]
mod cors_guard {
    use super::*;

    /// `create_app` 将 80 个 crate 的路由链式 `.merge()` 成一个巨型 axum Router。
    /// 实测（2026-12-01，显式栈线程逐档下探）构造过程仅需约 **336 KB** 栈：
    /// 320 KB 必溢出、336 KB 稳定通过，5 次重复一致。早年文档写的 64 MB 是
    /// 排查期给足余量的估计值，不是测量结果。
    ///
    /// 因此这里刻意用 **1 MB** 而不是"给足余量"：既仍留约 3 倍余量，又让本用例
    /// 从"验证能构造"升级为**栈用量棘轮**——将来路由继续增长到 3 倍以上就会红，
    /// 而不是等到某个平台的默认栈真的被撑爆。
    ///
    /// 该文件的 `[target.x86_64-pc-windows-msvc]` 链接参数只对 **Windows 主线程**
    /// 生效，对 `#[tokio::test]` 的 worker 线程无效（默认约 2MB）。历史上正是
    /// 因为依赖这个链接参数，本用例在 Linux/CI 上栈溢出 -> panic -> `cargo test`
    /// 以 exit code 101 结束，使 `cargo test --workspace --lib` 在任何平台都
    /// 无法通过（CI 历史：该 job 从未成功过一次）。
    ///
    /// 因此这里不再依赖平台链接参数，而是在显式指定栈大小的线程上构造 Router，
    /// 让测试行为与平台无关——显式栈也让"用多大栈"成为可测量的常量，
    /// 而不是散落在链接参数里的隐式假设。
    const CREATE_APP_STACK_SIZE: usize = 1024 * 1024;

    #[tokio::test]
    async fn create_app_builds_without_panic() {
        let pool = shared::testing::test_pool();
        let session_manager = shared::session::SessionManager::with_pool(pool.clone());
        let rate_limiter = shared::rate_limit::RateLimiter::new();

        // Build asserts: panics on route conflicts would surface here.
        // 在专用的大栈线程上构造，避免依赖平台特定的链接器 /STACK 参数。
        let handle = std::thread::Builder::new()
            .name("create_app_build".to_string())
            .stack_size(CREATE_APP_STACK_SIZE)
            .spawn(move || {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("build tokio runtime for create_app")
                    .block_on(async move {
                        create_app(pool, session_manager, rate_limiter)
                            .await
                            .expect("unified create_app must build without panic")
                    })
            })
            .expect("spawn create_app build thread");

        let _app = handle.join().expect("create_app must build without panic");
    }
}
