// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 会话精简行的 4 键 DTO（id/name/type/createTime）。
//! 对应 lib.rs 中 im_conversation_list_with_person / im_conversation_update /
//! im_conversation_id_single 共 3 处同形状的 Map::from_iter 手写映射。
//! 列名保持 snake_case 与 SELECT 别名一致；通过 serde rename 输出 camelCase JSON 键 createTime。
//! NULL 语义与手写代码一致：4 字段均为 NULL→""。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct ConversationSimpleRow {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub conversation_type: String,
    #[serde(rename = "createTime")]
    pub create_time: String,
}

impl ConversationSimpleRow {
    /// 从一行 4 列（id, name, type, create_time）的 SELECT 结果构造 DTO。
    pub fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            name: row.get::<_, Option<String>>("name").unwrap_or_default(),
            conversation_type: row.get::<_, Option<String>>("type").unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("create_time")
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, assert_legacy_null_semantics, function_body, row_get_columns,
        select_aliases_all, serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("conversation_simple_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 3] = [
        "im_conversation_list_with_person",
        "im_conversation_update",
        "im_conversation_id_single",
    ];

    /// serde 键（camelCase）必须与每个目标函数的数据 SELECT 别名一一对应。
    #[test]
    fn dto_contract_conversation_simple_fields_match_select() {
        let keys = serialized_keys(&ConversationSimpleRow::default());
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            let data_proj = sets
                .iter()
                .find(|aliases| aliases.len() == 4)
                .unwrap_or_else(|| panic!("{name}: 找不到 4 列数据投影，实际 {sets:?}"));
            assert_fields_match_aliases(&keys, data_proj, &[]);
        }
    }

    /// from_row 只能读这 4 个真实列，漏列会运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_conversation_simple_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 ConversationSimpleRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["create_time", "id", "name", "type"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 逐字段 NULL 语义：4 个字段 NULL→""。
    #[test]
    fn dto_contract_conversation_simple_null_semantics() {
        assert_legacy_null_semantics::<ConversationSimpleRow>("ConversationSimpleRow");
        let v = serde_json::to_value(ConversationSimpleRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 4, "DTO 必须恰好 4 键");
        assert_eq!(
            &v,
            &serde_json::json!({
                "id": "", "name": "", "type": "", "createTime": "",
            }),
            "各字段 NULL 语义不符手写代码"
        );
    }
}
