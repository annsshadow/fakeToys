// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// ──────────────────────────────────────────────────────────────────────────────
// shared_http — OA4Rust 的 HTTP 层（C7-S4）
//
// 从 shared 拆出：中间件、路由、会话、限流、响应信封、配置等。
// 数据库层（db/migrate/storage）与统一错误 AppError 在 shared_db，本 crate 通过
// 依赖使用它们，并把 `db` / `error` 作为同名模块 re-export，使迁移过来的代码中的
// `crate::db::…` / `crate::error::…` 路径保持不变。
//
// 下游仍通过 shared（facade）导入：`shared::middleware::…` 等路径不变。
// ──────────────────────────────────────────────────────────────────────────────

pub mod config;
pub mod crud;
pub mod graceful;
pub mod input_validation;
pub mod metrics;
pub mod middleware;
pub mod netguard;
pub mod panic_guard;
pub mod rate_limit;
pub mod response;
pub mod router;
pub mod session;

// 与 shared_db 的边界：错误类型与数据库模块归属 shared_db（理由见 shared_db/src/lib.rs），
// 这里 re-export 成同名模块，避免 HTTP 层重复定义。
pub use deadpool_postgres::Pool;
pub use shared_db::{AppError, db, error};

// 测试基建（shared_testkit 的源码），仅测试期可见。
#[cfg(test)]
pub(crate) use shared_testkit::testing;

#[cfg(test)]
mod tests_generated;
