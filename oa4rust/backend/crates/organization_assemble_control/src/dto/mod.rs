// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! C3 字段契约：handler 行映射的强类型 DTO。
//!
//! 沿用 surface crate 的风格：字段名保持 legacy 驼峰（前端按这些键取值），
//! 可空文本列用 `String` + `unwrap_or_default`（NULL → `""`）。契约测试
//! （测试名含 `dto_contract`）逐字段断言结构体字段 == SELECT 别名。

pub(crate) mod group_row;
pub(crate) mod identity;
pub(crate) mod import_result_row;
pub(crate) mod org_person_brief_row;
pub(crate) mod person_attribute_row;
pub(crate) mod person_card_row;
pub(crate) mod role;
pub(crate) mod unit_attribute_row;

#[cfg(test)]
pub(crate) mod contract;
