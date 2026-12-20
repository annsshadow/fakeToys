// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 列表信封 `{"count": N, "data": [...]}` 的强类型 DTO（C3，t929）。
//!
//! 取证：`file_core_entity` 里 3 处回执逐字相同：
//! `Map::from_iter([("count", Number::from(data.len() as i64)), ("data", Value::Array(data))])`。
//! `count` 是 `data` 的长度，`data` 是 `Vec<Value>`；没有查询行来源，故不提供 `from_row`。
//!
//! 口径（captain 已定）：**各 crate 自建同形 DTO**，不把这只结构搬进 `shared`——
//! 与 IdRow 等既有 per-crate DTO 一致，保持 crate 独立演进、无跨 crate 依赖。

use serde::Serialize;
use serde_json::Value;

/// 列表信封的一行：`{"count": <data 长度>, "data": [<原值>...]}`。
///
/// handler 里刻意写字面量 `DataListRow { count: data.len(), data }`：字段清单工具只把
/// **字面量构造**计入键（t885 口径），改写成方法调用会让 handler 从快照里消失。
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DataListRow {
    pub count: usize,
    pub data: Vec<Value>,
}

#[cfg(test)]
mod dto_contract_tests {
    use serde_json::json;

    use super::DataListRow;

    const SOURCE: &str = include_str!("../lib.rs");

    /// serde 键恰好 count、data（`serde_json::Map` 默认 BTreeMap ⇒ 字母序）。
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

    /// data 元素形状原样保留，count 是数字。
    #[test]
    fn data_list_row_keeps_element_shape() {
        let value = serde_json::to_value(DataListRow {
            count: 3,
            data: vec![json!({ "id": 1 }), json!(2), json!(null)],
        })
        .expect("可序列化");
        assert_eq!(value, json!({ "count": 3, "data": [{ "id": 1 }, 2, null] }));
    }

    /// 每处都替换干净：本文件恰好 3 处字面量，且不再残留手写 count 映射。
    #[test]
    fn data_list_row_used_once_per_site() {
        assert_eq!(SOURCE.matches("DataListRow {").count(), 3);
        assert!(
            !SOURCE.contains("Number::from(data.len() as i64)"),
            "仍残留手写 count 映射"
        );
    }

    /// 每处字面量都是 `count: data.len(), data`（忽略排版空白）。
    #[test]
    fn data_list_row_literal_derives_count_from_data() {
        for (i, segment) in SOURCE.split("DataListRow {").skip(1).enumerate() {
            let body = segment.split('}').next().unwrap_or(segment);
            let normalized = body
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .trim_end_matches(',')
                .to_string();
            assert_eq!(
                normalized,
                "count: data.len(), data",
                "第 {} 处 DataListRow 字面量必须 count=data.len() 且交 data，实际：{normalized}",
                i + 1
            );
        }
    }
}
