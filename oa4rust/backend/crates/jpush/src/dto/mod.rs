// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! jpush handler 行映射的强类型 DTO。
//!
//! 字段名保持 legacy 驼峰（前端按这些键取值）；契约测试（测试名含 `dto_contract`）
//! 逐字段断言序列化键 == SELECT 别名、from_row 列 == DTO 字段、NULL 语义逐字段。

pub(crate) mod device;
pub(crate) mod template;

#[cfg(test)]
pub(crate) mod contract;
