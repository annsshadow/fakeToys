// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! file_core_entity 的强类型行 DTO。
//!
//! 行映射来自 SeaORM `Model`（不是裸 SQL Row），因此契约口径是
//! 「serde 键 == 键常量」「from_model 字段 == DTO 字段」「实体列 == DTO 字段 ∪ 已声明不暴露列」。
//! 字段名保持 legacy 驼峰。

pub mod data_list_row;
pub mod file_summary_row;
