// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 删除回执 `{"id": "...", "deleted": <bool>}` 的强类型 DTO（C3，t939）。
//!
//! 取证：`general_assemble_control/src/lib.rs` 的 6 处 handler 手写同一形状：
//! `Map::from_iter([("id", Value::String(id)), ("deleted", Value::Bool(<布尔>))])`。
//! `id` 是路径参数；`deleted` 有两种来源：`shared::crud_delete` 的返回值（1 处）与
//! 受影响行数 `result > 0`（5 处）。**不是常量**；没有查询行来源，故不提供 `from_row`。
//!
//! 口径（captain 已定）：各 crate 自建同形 DTO，不扩大 shared 公开面。

use serde::Serialize;

/// 删除回执的一行：`{"id": "<id>", "deleted": <bool>}`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct IdDeletedRow {
    pub id: String,
    pub deleted: bool,
}

#[cfg(test)]
mod dto_contract_tests {
    use serde_json::json;

    use super::IdDeletedRow;

    const SOURCE: &str = include_str!("../lib.rs");

    #[test]
    fn id_deleted_row_serializes_exactly_two_keys() {
        let value = serde_json::to_value(IdDeletedRow {
            id: "abc".to_string(),
            deleted: true,
        })
        .expect("可序列化");
        let obj = value.as_object().expect("必须是对象");
        assert_eq!(obj.len(), 2, "只允许 id/deleted 两个键：{value}");
        assert_eq!(obj.get("id"), Some(&json!("abc")));
        assert_eq!(obj.get("deleted"), Some(&json!(true)));
        assert!(
            obj.get("deleted").and_then(|v| v.as_bool()).is_some(),
            "deleted 必须是布尔"
        );
        assert_eq!(
            obj.keys().cloned().collect::<Vec<_>>(),
            ["deleted".to_string(), "id".to_string()]
        );
    }

    #[test]
    fn id_deleted_row_false_stays_bool() {
        let value = serde_json::to_value(IdDeletedRow {
            id: "abc".to_string(),
            deleted: false,
        })
        .expect("可序列化");
        assert_eq!(value, json!({ "id": "abc", "deleted": false }));
    }

    #[test]
    fn id_deleted_row_used_once_per_site() {
        assert_eq!(SOURCE.matches("IdDeletedRow {").count(), 6);
        assert!(
            !SOURCE.contains("(\"deleted\".to_string(), Value::Bool("),
            "仍残留手写 deleted 映射"
        );
    }

    /// 两种逐字形态各多少处（crud_delete 返回值 1 处、受影响行数 5 处）。
    #[test]
    fn id_deleted_row_literal_passes_handler_values() {
        let mut from_crud = 0;
        let mut from_rows = 0;
        for (i, segment) in SOURCE.split("IdDeletedRow {").skip(1).enumerate() {
            let body = segment.split('}').next().unwrap_or(segment);
            let normalized = body
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .trim_end_matches(',')
                .to_string();
            match normalized.as_str() {
                "id, deleted: deleted" => from_crud += 1,
                "id, deleted: result > 0" => from_rows += 1,
                other => panic!("第 {} 处 IdDeletedRow 字面量形状不认识：{other}", i + 1),
            }
        }
        assert_eq!((from_crud, from_rows), (1, 5), "两种来源的处数与取证不符");
    }
}
