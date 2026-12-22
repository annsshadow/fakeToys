// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 列表信封 `{"count": N, "data": [...]}` 的强类型 DTO（C3，t952）。
//!
//! cms 里 3 处 `Map::from_iter([("count", ...), ("data", ...)])`：
//! - `list_from_table`：count 来自服务端 `COUNT(*)`；
//! - `list_from_table_filtered`：count 来自服务端 `COUNT(*)`；
//! - `document_u2_fields`：count 来自 `names.len()`。
//!
//! 与 `DataListRow` 的区别：本 DTO 的 count 是**条目总数**，来源不限；契约
//! **不**允许把它改写成 `data.len()`（服务端 total 与当前页长度可以不同）。
//! 全仓同键集还有 6 处（attendance 2 / express 2 / organization_assemble_express 1 /
//! processplatform_assemble_surface 1），未达 per-crate ≥3，见 note
//! `2026-12-21-t952-c3-count-total-family.md`。
//!
//! handler 里刻意写字面量构造：字段清单工具只把**字面量构造**计入键（t885 口径）。

use serde::Serialize;
use serde_json::Value;

/// 列表信封的一行：`{"count": <条目总数>, "data": [<原值>...]}`。
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TotaledListRow {
    pub count: i64,
    pub data: Vec<Value>,
}

#[cfg(test)]
mod dto_contract_tests {
    use serde_json::json;

    use crate::dto::contract::serialized_keys;

    use super::TotaledListRow;

    const LIB_SRC: &str = include_str!("../lib.rs");

    /// 3 处字面量所在函数（与 lib.rs 一一对应，按出现顺序）。
    const FAMILY: [&str; 3] = [
        "list_from_table",
        "list_from_table_filtered",
        "document_u2_fields",
    ];

    /// 每处字面量的归一化形状：count 是服务端/内存算出的总数，data 原样交给 DTO。
    /// 第三条 `names.len()` 是内存列表长度，但仍是「先算总数再交 data」，不是 DTO 内重算。
    const EXPECTED_LITERALS: [&str; 3] = [
        "count, data",
        "count, data",
        "count: names.len() as i64, data: names",
    ];

    /// 截取单个函数体：从 `async fn name(` 起，到下一个顶层函数定义行前为止。
    fn handler_body<'a>(src: &'a str, name: &str) -> &'a str {
        let needle = format!("async fn {name}(");
        let start = src
            .find(&needle)
            .unwrap_or_else(|| panic!("源码中找不到函数 {name}"));
        let rest = &src[start..];
        let end = ["\nasync fn ", "\npub async fn ", "\nfn "]
            .iter()
            .filter_map(|anchor| rest[1..].find(anchor).map(|e| e + 1))
            .min()
            .unwrap_or(rest.len());
        &rest[..end]
    }

    /// 契约 1/2：serde 键恰好 count、data（字母序）；count 是整数、data 是数组。
    #[test]
    fn totaled_list_row_serializes_exactly_two_keys() {
        let value = serde_json::to_value(TotaledListRow {
            count: 42,
            data: vec![json!({ "a": 1 }), json!("x")],
        })
        .expect("可序列化");
        let obj = value.as_object().expect("必须是对象");
        assert_eq!(obj.len(), 2, "只允许 count/data 两个键：{value}");
        assert_eq!(
            obj.keys().cloned().collect::<Vec<_>>(),
            ["count".to_string(), "data".to_string()]
        );
        assert!(obj["count"].is_i64(), "count 必须是整数：{value}");
        assert!(obj["data"].is_array(), "data 必须是数组：{value}");
        assert_eq!(
            serialized_keys(&TotaledListRow::default()),
            ["count".to_string(), "data".to_string()]
        );
    }

    /// 契约 3：data 元素形状原样保留；count 不被 data 长度改写
    ///（可以大于也可以小于 data.len()，这正是它与 DataListRow 的区别）。
    #[test]
    fn totaled_list_row_keeps_element_shape_and_count_not_derived() {
        let value = serde_json::to_value(TotaledListRow {
            count: 42,
            data: vec![json!({ "id": 1 }), json!(2), json!(null)],
        })
        .expect("可序列化");
        assert_eq!(
            value,
            json!({ "count": 42, "data": [{ "id": 1 }, 2, null] })
        );
    }

    /// 契约 4a：字面量总数 = 3，每个目标函数恰 1 次，且不再残留手写 count/data 映射。
    #[test]
    fn totaled_list_row_used_exactly_once_per_handler() {
        assert_eq!(
            LIB_SRC.matches("TotaledListRow {").count(),
            FAMILY.len(),
            "lib.rs 里 TotaledListRow 字面量总数必须与 FAMILY 一致（防止漏列/多列 handler）"
        );
        for name in FAMILY {
            let body = handler_body(LIB_SRC, name);
            assert_eq!(
                body.matches("TotaledListRow {").count(),
                1,
                "{name}: 必须恰好 1 次 TotaledListRow 字面量构造"
            );
            assert!(
                !body.contains("\"count\".to_string()"),
                "{name}: 仍残留手写 count 映射"
            );
            assert!(
                !body.contains("\"data\".to_string()"),
                "{name}: 仍残留手写 data 映射"
            );
        }
    }

    /// 契约 4b：每处字面量的 count 必须保留原有来源，不得由 data 重算（`data.len()`）
    /// 也不得加一；data 原样交给 DTO。
    #[test]
    fn totaled_list_row_literal_keeps_server_total() {
        for (i, segment) in LIB_SRC.split("TotaledListRow {").skip(1).enumerate() {
            let body = segment.split('}').next().unwrap_or(segment);
            let normalized = body
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .trim_end_matches(',')
                .to_string();
            assert_eq!(
                normalized,
                EXPECTED_LITERALS[i],
                "第 {} 处 TotaledListRow 字面量必须保留原 count 来源并交 data，实际：{normalized}",
                i + 1
            );
        }
    }
}
