// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! C3 字段契约：列表 handler 行映射的强类型 DTO。
//!
//! 每个结构体对应一个（或一组）SELECT 形状相同的 handler：字段名保持 legacy
//! 驼峰（前端按这些键取值），可空列用 `Option<T>`。契约测试（测试名含
//! `dto_contract`）逐字段断言结构体字段 == SELECT 别名，防止字段名或可空性
//! 漂移导致前端静默 undefined。

pub(crate) mod application;
pub(crate) mod attachment;
pub(crate) mod attachment_available;
pub(crate) mod count_row;
pub(crate) mod data;
pub(crate) mod designer;
pub(crate) mod draft;
pub(crate) mod filter;
pub(crate) mod id_row;
pub(crate) mod idtime;
pub(crate) mod invoice;
pub(crate) mod process_manager;
pub(crate) mod read;
pub(crate) mod record;
pub(crate) mod review;
pub(crate) mod snap;
pub(crate) mod surface;
pub(crate) mod task;
pub(crate) mod taskcompleted;
pub(crate) mod worklog;

#[cfg(test)]
pub(crate) mod contract;
pub mod id_deleted_row;
