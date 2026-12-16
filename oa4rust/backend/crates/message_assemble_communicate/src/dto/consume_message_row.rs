// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 消息消费行的 5 键 DTO（id/consume/content/sender/createTime）。
//! 对应 lib.rs 中 receive_list / consume_list_* / instant_list_* 共 10 处
//! 同形状的 Map::from_iter 手写映射。列名保持 snake_case 与 SELECT 别名一致；
//! 通过 serde rename 输出 camelCase JSON 键 createTime。
//! NULL 语义与手写代码一致：5 字段均为 NULL→""。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct ConsumeMessageRow {
    pub id: String,
    pub consume: String,
    pub content: String,
    pub sender: String,
    #[serde(rename = "createTime")]
    pub create_time: String,
}

impl ConsumeMessageRow {
    /// 从一行 5 列（id, consume, content, sender, create_time）的 SELECT 结果构造 DTO。
    pub fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            consume: row.get::<_, Option<String>>("consume").unwrap_or_default(),
            content: row.get::<_, Option<String>>("content").unwrap_or_default(),
            sender: row.get::<_, Option<String>>("sender").unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("create_time")
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, function_body, row_get_columns, select_aliases_all,
        serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("consume_message_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 10] = [
        "receive_list",
        "consume_list_consume_count_count",
        "consume_list_consume_person_person_count_count",
        "instant_list_currentperson_count_count_asc",
        "instant_list_currentperson_count_count_desc",
        "instant_list_currentperson_noim_count_count_desc",
        "instant_list_currentperson_not_consumed_count_count_asc",
        "instant_list_currentperson_not_consumed_count_count_desc",
        "instant_list_id_next_count",
        "instant_list_id_prev_count",
    ];

    /// serde 键（camelCase）必须与每个目标函数的数据 SELECT 别名一一对应。
    /// 部分函数另有 COUNT(*) 辅助 SELECT（用于 count 字段），只取含 5 列的那个投影。
    #[test]
    fn dto_contract_consume_message_fields_match_select() {
        let keys = serialized_keys(&ConsumeMessageRow::default());
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            let data_proj = sets
                .iter()
                .find(|aliases| aliases.len() == 5)
                .unwrap_or_else(|| panic!("{name}: 找不到 5 列数据投影，实际 {sets:?}"));
            assert_fields_match_aliases(&keys, data_proj, &[]);
        }
    }

    /// from_row 只能读这 5 个真实列，漏列会运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_consume_message_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 ConsumeMessageRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["consume", "content", "create_time", "id", "sender"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 逐字段 NULL 语义：5 个字段 NULL→""。
    #[test]
    fn dto_contract_consume_message_null_semantics() {
        let v = serde_json::to_value(ConsumeMessageRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 5, "DTO 必须恰好 5 键");
        let expected = serde_json::json!({
            "id": "", "consume": "", "content": "", "sender": "", "createTime": "",
        });
        assert_eq!(&v, &expected, "各字段 NULL 语义不符手写代码");
    }
}
