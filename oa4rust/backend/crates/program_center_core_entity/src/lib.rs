// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::Router;
use deadpool_postgres::Pool;

pub mod entities;
pub mod handlers;
pub mod routes;

pub use routes::router;

const MAX_NAME_LEN: usize = 200;
const MAX_TEXT_LEN: usize = 500;
const MAX_LONG_TEXT_LEN: usize = 2000;

// 本 crate 的 5 个既有子 router 返回 `Router::new()` 是把 `/program/*`
// 让渡给 program_center crate 的历史决策；该 crate 当前是空骨架，收藏端点
// （handlers/collect.rs）是全工作区唯一实现，路径互不重叠。在此重复注册
// 既有路径会 panic axum（"Overlapping method route"，见 handlers/application.rs 注释）。
//
// 2026-10-24：删掉这里曾经的空转 SeaORM 池创建（`create_sea_orm_pool().await.ok()`）——
// 每次启动多建最多 20 条连接的池却零路由消费，白占 PG 连接额度，
// `.ok()` 还把初始化失败吞掉。子 router 的 `_db` 参数保持签名（下划线
// 标记弃用），传 None 即无需改动 5 个 handler 文件。
pub fn program_center_core_entity_router(pool: Pool) -> Router {
    Router::new()
        .merge(handlers::application::_router(pool.clone(), None))
        .merge(handlers::script::_router(pool.clone(), None))
        .merge(handlers::invoke::_router(pool.clone(), None))
        .merge(handlers::agent::_router(pool.clone(), None))
        .merge(handlers::collect::_router(pool.clone(), None))
        .merge(handlers::structure::_router(pool, None))
}

#[cfg(test)]
pub fn program_center_mock_router(_db: sea_orm::DatabaseConnection) -> Router {
    use axum::routing::get;
    Router::new()
        .route(
            "/program/application/list",
            get(|| async { "ok" }),
        )
        .route("/program/script/list", get(|| async { "ok" }))
        .route("/program/invoke/list", get(|| async { "ok" }))
        .route("/program/agent/list", get(|| async { "ok" }))
        .route("/program/structure/list", get(|| async { "ok" }))
}

#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;
#[cfg(test)]
mod tests_collect;

#[cfg(test)]
pub fn test_router(pool: deadpool_postgres::Pool) -> axum::Router {
    // collect 的端点不在 5 个历史子 router 里（见 handlers/collect.rs 注释），
    // mock router 不含它们；生成的路由探针需要真实注册，故并上真实 collect router。
    crate::program_center_mock_router(sea_orm::DatabaseConnection::default())
        .merge(crate::handlers::collect::_router(pool, None))
}
