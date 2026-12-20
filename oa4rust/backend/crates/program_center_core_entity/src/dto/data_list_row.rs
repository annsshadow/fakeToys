// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 列表信封 `{"count": N, "data": [...]}` 的强类型 DTO（C3，t933）。
//!
//! 取证：`program_center_core_entity` 的五个 handler 文件各 1 处，回执逐字相同：
//! `Map::from_iter([("count", Number::from(data.len() as i64)), ("data", Value::Array(data))])`。
//! `count` 是 `data` 的长度，`data` 是 `Vec<Value>`；没有查询行来源，故不提供 `from_row`。
//!
//! 口径（captain 已定）：**各 crate 自建同形 DTO**，不把这只结构搬进 `shared`。

use serde::Serialize;
use serde_json::Value;

/// 列表信封的一行：`{"count": <data 长度>, "data": [<原值>...]}`。
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DataListRow {
    pub count: usize,
    pub data: Vec<Value>,
}

#[cfg(test)]
mod dto_contract_tests {
    use serde_json::json;

    use super::DataListRow;

    /// 五个落点各 1 处（路径相对本文件：src/dto/ → ../handlers/）。
    const HANDLERS: [(&str, &str); 5] = [
        ("agent", include_str!("../handlers/agent.rs")),
        ("application", include_str!("../handlers/application.rs")),
        ("invoke", include_str!("../handlers/invoke.rs")),
        ("script", include_str!("../handlers/script.rs")),
        ("structure", include_str!("../handlers/structure.rs")),
    ];

    #[test]
    fn data_list_row_serializes_exactly_two_keys() {
        let value = serde_json::to_value(DataListRow {
            count: 2,
            data: vec![json!({ "a": 1 }), json!("x")],
        })
        .expect("可序列化");
        let obj = value.as_object().expect("必须是对象");
        assert_eq!(obj.len(), 2, "只允许 count/data 两个键：{value}");
        assert_eq!(
            obj.keys().cloned().collect::<Vec<_>>(),
            ["count".to_string(), "data".to_string()]
        );
    }

    #[test]
    fn data_list_row_keeps_element_shape() {
        let value = serde_json::to_value(DataListRow {
            count: 3,
            data: vec![json!({ "id": 1 }), json!(2), json!(null)],
        })
        .expect("可序列化");
        assert_eq!(value, json!({ "count": 3, "data": [{ "id": 1 }, 2, null] }));
    }

    #[test]
    fn data_list_row_used_once_per_site() {
        let total: usize = HANDLERS
            .iter()
            .map(|(_, src)| src.matches("DataListRow {").count())
            .sum();
        assert_eq!(total, 5, "五个 handler 文件合计必须 5 处字面量");
        for (name, src) in HANDLERS {
            assert_eq!(
                src.matches("DataListRow {").count(),
                1,
                "{name}: 必须恰好 1 处"
            );
            assert!(
                !src.contains("Number::from(data.len() as i64)"),
                "{name}: 仍残留手写 count 映射"
            );
        }
    }

    #[test]
    fn data_list_row_literal_derives_count_from_data() {
        for (name, src) in HANDLERS {
            let segment = src.split("DataListRow {").nth(1).unwrap_or("");
            let body = segment.split('}').next().unwrap_or(segment);
            let normalized = body
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .trim_end_matches(',')
                .to_string();
            assert_eq!(
                normalized, "count: data.len(), data",
                "{name}: 字面量必须 count=data.len() 且交 data，实际：{normalized}"
            );
        }
    }
}
