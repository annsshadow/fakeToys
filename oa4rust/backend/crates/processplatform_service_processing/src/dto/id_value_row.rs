// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 写操作回执 `{"id": "...", "value": true}` 的强类型 DTO（C3，t934）。
//!
//! 取证：`u2.rs` 里 14 处 `ok(json!({ "id": <id 表达式>, "value": true }))`：
//! `id` 是 handler 局部值（参数或刚写入行的 id，变量名 id/rid/work），`value` 恒为**常量 true**。
//! 另 1 处 `{ "id": id, "value": data }`（`u2.rs:296`）的 value 是数据，不属于本族、保留手写。
//!
//! 口径（captain 已定）：**各 crate 自建同形 DTO**，不把这只结构搬进 `shared`。

use serde::Serialize;

/// 写操作回执的一行：`{"id": "<id>", "value": true}`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct IdValueRow {
    pub id: String,
    pub value: bool,
}

#[cfg(test)]
mod dto_contract_tests {
    use serde_json::json;

    use super::IdValueRow;

    const SOURCE: &str = include_str!("../u2.rs");

    #[test]
    fn id_value_row_serializes_exactly_two_keys() {
        let value = serde_json::to_value(IdValueRow {
            id: "abc".to_string(),
            value: true,
        })
        .expect("可序列化");
        let obj = value.as_object().expect("必须是对象");
        assert_eq!(obj.len(), 2, "只允许 id/value 两个键：{value}");
        assert_eq!(obj.get("id"), Some(&json!("abc")));
        assert_eq!(obj.get("value"), Some(&json!(true)));
        assert!(
            obj.get("value").and_then(|v| v.as_bool()).is_some(),
            "value 必须是布尔"
        );
        // serde_json::Map 默认 BTreeMap ⇒ 字母序。
        assert_eq!(
            obj.keys().cloned().collect::<Vec<_>>(),
            ["id".to_string(), "value".to_string()]
        );
    }

    #[test]
    fn id_value_row_false_stays_bool() {
        let value = serde_json::to_value(IdValueRow {
            id: "abc".to_string(),
            value: false,
        })
        .expect("可序列化");
        assert_eq!(value, json!({ "id": "abc", "value": false }));
    }

    #[test]
    fn id_value_row_used_once_per_site() {
        assert_eq!(SOURCE.matches("IdValueRow {").count(), 14);
    }

    #[test]
    fn id_value_row_literal_passes_handler_id_and_true() {
        for (i, segment) in SOURCE.split("IdValueRow {").skip(1).enumerate() {
            let body = segment.split('}').next().unwrap_or(segment);
            let normalized = body
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .trim_end_matches(',')
                .to_string();
            assert!(
                [
                    "id: id, value: true",
                    "id: rid, value: true",
                    "id: work, value: true"
                ]
                .contains(&normalized.as_str()),
                "第 {} 处 IdValueRow 字面量形状不对：{normalized}",
                i + 1
            );
        }
    }
}
