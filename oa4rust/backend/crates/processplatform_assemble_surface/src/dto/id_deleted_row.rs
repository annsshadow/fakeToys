// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 删除回执 `{"id": "...", "deleted": <bool>}` 的强类型 DTO（C3，t941）。
//!
//! 取证：`processplatform_assemble_surface` 4 处手写同形：
//! `Map::from_iter([("id", Value::String(id)), ("deleted", Value::Bool(<布尔>))])`
//! —— `attachment.rs:181/:1236` 是常量 `true`，`attachment.rs:287` 与 `snap.rs:50`
//! 是受影响行数 `n > 0`。`id` 是路径参数；没有查询行来源，故不提供 `from_row`。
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

    const ATTACHMENT: &str = include_str!("../attachment.rs");
    const SNAP: &str = include_str!("../snap.rs");

    fn sources() -> [(&'static str, &'static str); 2] {
        [("attachment.rs", ATTACHMENT), ("snap.rs", SNAP)]
    }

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
        let total: usize = sources()
            .iter()
            .map(|(_, src)| src.matches("IdDeletedRow {").count())
            .sum();
        assert_eq!(total, 4);
    }

    /// 两种逐字形态各多少处：常量 true 2 处、`n > 0` 2 处。
    #[test]
    fn id_deleted_row_literal_passes_handler_values() {
        let mut constants = 0;
        let mut from_rows = 0;
        for (file, src) in sources() {
            for segment in src.split("IdDeletedRow {").skip(1) {
                let body = segment.split('}').next().unwrap_or(segment);
                let normalized = body
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .trim_end_matches(',')
                    .to_string();
                match normalized.as_str() {
                    "id, deleted: true" => constants += 1,
                    "id, deleted: n > 0" => from_rows += 1,
                    other => panic!("{file}: IdDeletedRow 字面量形状不认识：{other}"),
                }
            }
        }
        assert_eq!((constants, from_rows), (2, 2), "两种来源的处数与取证不符");
    }
}
