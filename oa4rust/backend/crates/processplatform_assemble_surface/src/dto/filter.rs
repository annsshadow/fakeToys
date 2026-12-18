// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 过滤属性候选值的 DTO（`guards::filter_attr_options` 的元素）。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 一个「过滤下拉候选」：`{value, name, count}`。
///
/// 键集与 legacy 手写 map 完全一致；`name` 在名称列为空时回退到 value。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterAttributeOption {
    pub value: String,
    pub name: String,
    pub count: i64,
}

impl FilterAttributeOption {
    /// 对应 `SELECT <v> AS v, MAX(<n>) AS n, COUNT(*) AS c FROM <table> ... GROUP BY <v>`。
    /// 每个字段都内联 `row.get`，让字段清单工具能把字段背书到真实列。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            value: row.get::<_, Option<String>>("v").unwrap_or_default(),
            name: {
                let n = row.get::<_, Option<String>>("n").unwrap_or_default();
                if n.is_empty() {
                    row.get::<_, Option<String>>("v").unwrap_or_default()
                } else {
                    n
                }
            },
            count: row.get("c"),
        }
    }
}

#[cfg(test)]
mod filter_attribute_option_contract_tests {
    use crate::dto::contract::serialized_keys;

    use super::FilterAttributeOption;

    #[test]
    fn dto_contract_filter_attribute_option_shape() {
        assert_eq!(
            serialized_keys(&FilterAttributeOption::default()),
            vec!["count", "name", "value"],
            "键集必须与 legacy 完全一致（value, name, count）"
        );
        assert_eq!(
            serde_json::to_value(FilterAttributeOption::default()).expect("DTO 必须可序列化"),
            serde_json::json!({"value": "", "name": "", "count": 0})
        );
    }
}
