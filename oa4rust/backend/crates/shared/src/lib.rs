// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// ──────────────────────────────────────────────────────────────────────────────
// shared — OA4Rust 项目共享库的 facade（C7-S3/S4）
//
// 本 crate 只做转发：真正实现分布在
//   - shared_db   ：数据库层（db、migrate、storage）与统一错误 AppError
//   - shared_http ：HTTP 层（middleware、router、session、rate_limit、response…）
//   - shared_testkit：测试基建（testing、mock_client）
// 所有 `shared::x` 导入路径保持不变，下游 crate 无需修改。
// ──────────────────────────────────────────────────────────────────────────────

// C7-S2：测试替身的源码归属 shared_testkit（crates/shared_testkit/src/），
// 这里用 #[path] 编译同一份源码，而不是加 Cargo 依赖边：
// shared_testkit 依赖 shared 的生产类型，若 shared 再依赖它就会成环
// （Cargo 解析期直接拒绝）。详见 shared_testkit/src/lib.rs 的 crate 文档。
#[cfg(feature = "testing")]
#[path = "../../shared_testkit/src/mock_client.rs"]
pub mod mock_client;
#[cfg(feature = "testing")]
#[path = "../../shared_testkit/src/testing.rs"]
pub mod testing;

// C7-S3：数据库层整体迁到 shared_db，这里保持原模块路径
// （shared::db::* / shared::migrate::* / shared::storage::* / shared::error::*）。
pub use shared_db::{
    AppError, ControlClient, ControlClientFuture, ControlPool, DynControlPool, RowGet, identity,
};
pub use shared_db::{db, error, migrate, storage};

// C7-S4：HTTP 层整体迁到 shared_http，模块路径同样原样转发。
pub use shared_http::crud::{
    CrudSpec, crud_create, crud_delete, crud_delete_owned, crud_save, crud_save_owned,
};
pub use shared_http::rate_limit::RateLimiter;
pub use shared_http::session::SessionManager;
pub use shared_http::{
    config, crud, graceful, input_validation, metrics, middleware, netguard, panic_guard,
    rate_limit, response, router, session,
};

pub use deadpool_postgres::Pool;

/// 日历访问语义（t159）：SQL 版与 ORM 版共用。
pub mod calendar_access;

#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
