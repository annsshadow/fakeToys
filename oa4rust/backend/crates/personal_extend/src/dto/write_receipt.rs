// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 写操作回执的强类型 DTO（C3，t948）。
//!
//! 取证：`personal_extend` 的 `personal.rs` 里 2 处 `{id, saved}`、1 处 `{id, created}`。
//! `id` 是 handler 局部值；`saved` / `created` 是写回执布尔（常量 true 或 crud 返回值）。
//!
//! 口径（captain 已定）：各 crate 自建同形 DTO，不扩大 shared 公开面。

use serde::Serialize;

/// 保存回执的一行：`{"id": "<id>", "saved": <bool>}`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct IdSavedRow {
    pub id: String,
    pub saved: bool,
}

/// 创建回执的一行：`{"id": "<id>", "created": <bool>}`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct IdCreatedRow {
    pub id: String,
    pub created: bool,
}

#[cfg(test)]
mod dto_contract_tests {
    use serde_json::json;

    use super::{IdCreatedRow, IdSavedRow};

    const SOURCE: &str = include_str!("../personal.rs");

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
    fn id_created_row_serializes_exactly_two_keys() {
        let value = serde_json::to_value(IdCreatedRow {
            id: "abc".to_string(),
            created: false,
        })
        .expect("可序列化");
        assert_eq!(value, json!({ "id": "abc", "created": false }));
    }

    #[test]
    fn used_once_per_site() {
        assert_eq!(SOURCE.matches("IdSavedRow {").count(), 2);
        assert_eq!(SOURCE.matches("IdCreatedRow {").count(), 1);
    }

    #[test]
    fn literal_forms_match_the_measured_ones() {
        let mut saved: Vec<String> = SOURCE
            .split("IdSavedRow {")
            .skip(1)
            .map(|seg| normalize(seg))
            .collect();
        saved.sort();
        assert_eq!(
            saved,
            [
                "id: final_id, saved: true".to_string(),
                "id: id, saved: saved".to_string()
            ],
            "IdSavedRow 字面量形态与取证不符"
        );
        let mut created: Vec<String> = SOURCE
            .split("IdCreatedRow {")
            .skip(1)
            .map(|seg| normalize(seg))
            .collect();
        created.sort();
        assert_eq!(
            created,
            ["id: id, created: true".to_string()],
            "IdCreatedRow 字面量形态与取证不符"
        );
    }

    fn normalize(segment: &str) -> String {
        let body = segment.split('}').next().unwrap_or(segment);
        let text = body.split_whitespace().collect::<Vec<_>>().join(" ");
        text.trim_end_matches(',').to_string()
    }
}
