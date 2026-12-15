// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! shared_testkit — shared 的测试基建（C7-S2）。
//!
//! 本 crate 拥有原 `shared::testing` / `shared::mock_client` 的源码，
//! `shared` 在 `testing` feature 下按同一份源码暴露 `shared::testing::*`，
//! 因此 65 个下游 crate 的导入路径不变。
//!
//! ## 为什么 shared 不通过 Cargo 依赖本 crate
//!
//! 本 crate 必须依赖 `shared`（它要用 `RowGet`/`ControlClient`/`SecurityState`
//! 等生产类型）。若 `shared` 反过来依赖本 crate 以 re-export，就形成
//! `shared → shared_testkit → shared` 的包依赖环，Cargo 在解析阶段直接拒绝：
//!
//! ```text
//! error: cyclic package dependency: package `shared` depends on itself.
//! ```
//!
//! 因此 `shared` 用 `#[path]` 引用本 crate 的同一份源码（源码只有一个副本，
//! 归属本 crate），等 C7-S3/S4 把 shared 拆成 shared_db/shared_http 之后，
//! 本 crate 可以改为依赖那些更底层的 crate，届时即可换成普通的 Cargo 依赖边。

// 被移动的 testing/mock_client 源码通过 `crate::...` 引用 shared 的生产模块；
// 这些私有导入让同一份源码在本 crate 内也能解析到相同实体。
use shared::db;
use shared::error;
use shared::middleware;
#[cfg(test)]
use shared::rate_limit;
use shared::session;

pub use shared::{ControlClient, ControlPool, DynControlPool, RowGet};

pub mod mock_client;
pub mod testing;
