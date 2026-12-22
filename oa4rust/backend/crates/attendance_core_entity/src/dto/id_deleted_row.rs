// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 删除回执 `{"id": "...", "deleted": <bool>}` 的强类型 DTO（C3，t943）。
//!
//! 取证：`attendance_core_entity/src/lib.rs` 2 处手写同形：
//! `Map::from_iter([("id", Value::String(id)), ("deleted", Value::Bool(<布尔>))])`。
//! `:309` 是常量 `true`（`query_one_raw` 返回 Some 才走到成功分支，否则
//! `ownership_error` 提前返回）；`:452` 是 `DeleteResult::rows_affected > 0`。
//! `id` 是路径参数；没有查询行来源，故不提供 `from_row`。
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
        assert_eq!(SOURCE.matches("IdDeletedRow {").count(), 2);
    }

    /// 两种逐字形态各多少处：`deleted.rows_affected > 0` 1 处、常量 true 1 处。
    #[test]
    fn id_deleted_row_literal_passes_handler_values() {
        let mut from_rows = 0;
        let mut constants = 0;
        for segment in SOURCE.split("IdDeletedRow {").skip(1) {
            let body = segment.split('}').next().unwrap_or(segment);
            let normalized = body
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .trim_end_matches(',')
                .to_string();
            match normalized.as_str() {
                "id, deleted: deleted.rows_affected > 0" => from_rows += 1,
                "id, deleted: true" => constants += 1,
                other => panic!("IdDeletedRow 字面量形状不认识：{other}"),
            }
        }
        assert_eq!((from_rows, constants), (1, 1), "两种来源的处数与取证不符");
    }
}
