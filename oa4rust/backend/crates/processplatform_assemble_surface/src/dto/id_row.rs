// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `{"id": <id>}` 写操作回执的强类型 DTO（C3，t889）。

use serde::Serialize;

/// 只有 id 的响应行：创建 / 上传 / 保存类 handler 的回执。
///
/// NULL 语义不适用：id 由服务端生成（uuid / 序列号），不会为 NULL。这些 handler
/// 也没有查询行，所以不提供 `from_row`，只提供 [`IdRow::from_id`]。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct IdRow {
    pub id: String,
}

impl IdRow {
    /// 从已生成的 id 构造。
    ///
    /// 注意：handler 里刻意写成 `IdRow { id }` 字面量 —— 字段清单工具只把
    /// **字面量构造**（t885）计入键；改成 `IdRow::from_id(id)` 会让这些 handler
    /// 从快照里整条消失。本方法保留给测试与未来的行来源。
    #[allow(dead_code)]
    pub(crate) fn from_id(id: String) -> Self {
        Self { id }
    }
}

#[cfg(test)]
mod id_row_contract_tests {
    use super::IdRow;

    /// serde 键集合 == 期望（恰好一个 id），且形状稳定。
    #[test]
    fn id_row_serializes_exactly_one_key_id() {
        let value = serde_json::to_value(IdRow::from_id("abc".to_string())).expect("可序列化");
        let obj = value.as_object().expect("必须是对象");
        assert_eq!(obj.len(), 1, "只允许一个键：{value}");
        assert_eq!(obj.get("id"), Some(&serde_json::json!("abc")));
    }

    /// NULL 语义不适用（id 非空来源）；默认值必须是空串而不是 null。
    #[test]
    fn id_row_default_is_empty_string_not_null() {
        let value = serde_json::to_value(IdRow::default()).expect("可序列化");
        assert_eq!(value, serde_json::json!({ "id": "" }));
    }
}
