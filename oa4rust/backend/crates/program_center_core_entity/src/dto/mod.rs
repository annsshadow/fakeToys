// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! program_center_core_entity 的强类型行 DTO。
//!
//! 本 crate 的行映射全部来自 SeaORM `Model`（不是裸 SQL Row），所以契约测试的口径是
//! 「serde 键 == 手写 Map 的键字面量」「from_model 读的模型字段 == DTO 字段」，
//! 而不是 from_row/SELECT 别名。字段名保持 legacy 驼峰。

pub mod agent_row;
pub mod application_row;
pub mod data_list_row;
pub mod invoke_row;
pub mod script_row;
pub mod structure_row;

#[cfg(test)]
pub(crate) mod contract_support;
