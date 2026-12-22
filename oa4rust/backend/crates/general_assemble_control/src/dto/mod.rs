// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 通用组装行映射的强类型 DTO（t61）。
//!
//! 字段名保持 legacy 驼峰（前端按这些键取值）；可空文本列用 `String` +
//! `unwrap_or_default`（NULL → `""`），严格复刻旧手写 `Map::from_iter` 的语义。
//! 契约测试（测试名含 `dto_contract`）逐字段断言 serde 键 == SELECT 别名、
//! from_row 列 == DTO 字段、NULL → ""。

pub(crate) mod area_row;
pub(crate) mod id_deleted_row;
pub(crate) mod invoice_row;
pub(crate) mod worktime_flag_row;

pub(crate) use area_row::AreaRow;
pub(crate) use invoice_row::InvoiceRow;
pub(crate) use worktime_flag_row::{WorktimeFlag, WorktimeFlagRow};

#[cfg(test)]
pub(crate) mod contract;
pub mod write_receipt;
