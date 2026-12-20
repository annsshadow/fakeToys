// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 写操作回执的强类型 DTO（C3，t948）。
//!
//! 取证：`file_assemble_control/src/lib.rs` 2 处手写
//! `Map::from_iter([("id", Value::String(id)), ("saved", Value::Bool(true))])`。
//! `id` 是 handler 局部值；`saved` 是成功回执的常量 `true`（失败走 `AppError` 或 error 信封）。
//!
//! 口径（captain 已定）：各 crate 自建同形 DTO，不扩大 shared 公开面。

use serde::Serialize;

/// 保存回执的一行：`{"id": "<id>", "saved": <bool>}`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct IdSavedRow {
    pub id: String,
    pub saved: bool,
}

#[cfg(test)]
mod dto_contract_tests {
    use serde_json::json;

    use super::IdSavedRow;

    const SOURCE: &str = include_str!("../lib.rs");

    #[test]
    fn id_saved_row_serializes_exactly_two_keys() {
        let value = serde_json::to_value(IdSavedRow {
            id: "abc".to_string(),
            saved: true,
        })
        .expect("可序列化");
        let obj = value.as_object().expect("必须是对象");
        assert_eq!(obj.len(), 2, "只允许 id/saved 两个键：{value}");
        assert_eq!(obj.get("id"), Some(&json!("abc")));
        assert_eq!(obj.get("saved"), Some(&json!(true)));
        assert!(
            obj.get("saved").and_then(|v| v.as_bool()).is_some(),
            "saved 必须是布尔"
        );
        assert_eq!(
            obj.keys().cloned().collect::<Vec<_>>(),
            ["id".to_string(), "saved".to_string()]
        );
    }

    #[test]
    fn id_saved_row_false_stays_bool() {
        let value = serde_json::to_value(IdSavedRow {
            id: "abc".to_string(),
            saved: false,
        })
        .expect("可序列化");
        assert_eq!(value, json!({ "id": "abc", "saved": false }));
    }

    #[test]
    fn id_saved_row_used_once_per_site() {
        assert_eq!(SOURCE.matches("IdSavedRow {").count(), 2);
    }

    #[test]
    fn id_saved_row_literal_passes_handler_values() {
        for (i, segment) in SOURCE.split("IdSavedRow {").skip(1).enumerate() {
            let body = segment.split('}').next().unwrap_or(segment);
            let normalized = body
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .trim_end_matches(',')
                .to_string();
            assert_eq!(
                normalized,
                "id, saved: true",
                "第 {} 处 IdSavedRow 字面量必须回传 id 且 saved: true，实际：{normalized}",
                i + 1
            );
        }
    }
}
