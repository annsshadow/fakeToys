// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 列表信封 `{"count": N, "data": [...]}` 的强类型 DTO（C3，t928）。
//!
//! 取证：`express/src/batch_query.rs` 里 7 处批量查询回执逐字相同：
//! `Map::from_iter([("count", Number::from(data.len() as i64)), ("data", Value::Array(data))])`。
//! `count` 是 `data` 的长度（计算值，但只依赖同一份 data），`data` 是 `Vec<Value>`。
//! 没有查询行来源，故不提供 `from_row`。
//!
//! 全仓同形状还有 38 处（跨其它 crate），是否抽共享 DTO 另议（见 note
//! `2026-12-21-t928-c3-count-data-subset.md`）。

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

    const SOURCE: &str = include_str!("../batch_query.rs");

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

    /// data 元素形状原样保留（对象/标量都不被改写），count 是数字。
    #[test]
    fn data_list_row_keeps_element_shape() {
        let value = serde_json::to_value(DataListRow {
            count: 3,
            data: vec![json!({ "id": 1 }), json!(2), json!(null)],
        })
        .expect("可序列化");
        assert_eq!(value, json!({ "count": 3, "data": [{ "id": 1 }, 2, null] }));
    }

    /// 每处都替换干净：batch_query.rs 里恰好 7 处字面量，且不再残留手写 count 映射。
    #[test]
    fn data_list_row_used_once_per_site() {
        assert_eq!(
            SOURCE.matches("DataListRow {").count(),
            7,
            "batch_query.rs 里 DataListRow 字面量总数必须与 t924 survey 的 7 处一致"
        );
        assert!(
            !SOURCE.contains("Number::from(data.len() as i64)"),
            "仍残留手写 count 映射"
        );
    }

    /// 每处字面量都把 count 构造成 data.len() 且把 data 交给 DTO（忽略排版空白）。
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
