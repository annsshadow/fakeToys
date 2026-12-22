// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 消息列表行的 6 键 DTO（id/conversationId/content/sender/type/createTime）。
//! 对应 lib.rs 中 im_msg_list_object / im_msg_list_page_size_size /
//! message_list_paging_page_size_size 共 3 处同形状的 Map::from_iter 手写映射。
//! 三处 SELECT 均精确投影 6 列（id, conversation_id, content, sender, type, create_time），
//! 第三处仅 WHERE 由常量谓词 format! 拼装，投影列不变。
//! 列名保持 snake_case 与 SELECT 别名一致；通过 serde rename 输出 camelCase JSON 键。
//! NULL 语义与手写代码一致：6 字段均为 NULL→""。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct MessageRow {
    pub id: String,
    #[serde(rename = "conversationId")]
    pub conversation_id: String,
    pub content: String,
    pub sender: String,
    #[serde(rename = "type")]
    pub message_type: String,
    #[serde(rename = "createTime")]
    pub create_time: String,
}

impl MessageRow {
    /// 从一行 6 列（id, conversation_id, content, sender, type, create_time）的 SELECT 结果构造 DTO。
    pub fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            conversation_id: row
                .get::<_, Option<String>>("conversation_id")
                .unwrap_or_default(),
            content: row.get::<_, Option<String>>("content").unwrap_or_default(),
            sender: row.get::<_, Option<String>>("sender").unwrap_or_default(),
            message_type: row.get::<_, Option<String>>("type").unwrap_or_default(),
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

    const DTO_SRC: &str = include_str!("message_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 3] = [
        "im_msg_list_object",
        "im_msg_list_page_size_size",
        "message_list_paging_page_size_size",
    ];

    /// serde 键（camelCase）必须与每个目标函数的数据 SELECT 别名一一对应。
    /// page_size_size 有两条分支 SELECT（带/不带会话过滤），均取 6 列投影；
    /// paging 的 SELECT 在 format! 里且投影列用 Rust 续行（`\` + 换行）跨行书写，
    /// 先把续行压平再交给 select_aliases_all，否则末列别名会被解析成空串。
    #[test]
    fn dto_contract_message_fields_match_select() {
        let keys = serialized_keys(&MessageRow::default());
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let flat = body.replace("\r\n", "\n").replace("\\\n", "");
            let sets = select_aliases_all(&flat, "SELECT ", " FROM ");
            let data_proj = sets
                .iter()
                .find(|aliases| aliases.len() == 6)
                .unwrap_or_else(|| panic!("{name}: 找不到 6 列数据投影，实际 {sets:?}"));
            assert_fields_match_aliases(&keys, data_proj, &[]);
        }
    }

    /// from_row 只能读这 6 个真实列，漏列会运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_message_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 MessageRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            [
                "content",
                "conversation_id",
                "create_time",
                "id",
                "sender",
                "type"
            ],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 逐字段 NULL 语义：6 个字段 NULL→""。
    #[test]
    fn dto_contract_message_null_semantics() {
        assert_legacy_null_semantics::<MessageRow>("MessageRow");
        let v = serde_json::to_value(MessageRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 6, "DTO 必须恰好 6 键");
        assert_eq!(
            &v,
            &serde_json::json!({
                "id": "", "conversationId": "", "content": "", "sender": "",
                "type": "", "createTime": "",
            }),
            "各字段 NULL 语义不符手写代码"
        );
    }
}
