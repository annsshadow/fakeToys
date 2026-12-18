// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `x_general_invoice` 单行 DTO（`attachment_u2b_invoice_info` 的响应）。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 发票详情的对外 JSON。
///
/// 键集与 legacy 手写 `Map::from_iter` 完全一致；文本列沿用
/// `row.get::<_, Option<String>>().unwrap_or_default()`（NULL → ""），
/// `amount` 保留 legacy 的 `Number::from_f64(amount).unwrap_or(0)`
/// （NaN/Infinity → 0；直接序列化 f64 会把非有限值变成 null）。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceInfoRow {
    pub id: String,
    pub number: String,
    pub date: String,
    pub amount: serde_json::Number,
    pub status: String,
    pub person: String,
    pub name: String,
    pub extension: String,
}

impl Default for InvoiceInfoRow {
    fn default() -> Self {
        Self {
            id: String::new(),
            number: String::new(),
            date: String::new(),
            // serde_json::Number 没有 Default：0 是 legacy 的兜底值。
            amount: serde_json::Number::from(0),
            status: String::new(),
            person: String::new(),
            name: String::new(),
            extension: String::new(),
        }
    }
}

impl InvoiceInfoRow {
    /// 对应 `SELECT id, number, date, amount::double precision AS amount,
    /// status, xperson, xname, xextension FROM x_general_invoice WHERE id = $1`。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            number: row.get::<_, Option<String>>("number").unwrap_or_default(),
            date: row.get::<_, Option<String>>("date").unwrap_or_default(),
            amount: serde_json::Number::from_f64(row.get::<_, f64>("amount"))
                .unwrap_or_else(|| serde_json::Number::from(0)),
            status: row.get::<_, Option<String>>("status").unwrap_or_default(),
            person: row.get::<_, Option<String>>("xperson").unwrap_or_default(),
            name: row.get::<_, Option<String>>("xname").unwrap_or_default(),
            extension: row
                .get::<_, Option<String>>("xextension")
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod invoice_info_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, function_body, legacy_key, row_get_columns, select_aliases,
        serialized_keys,
    };

    use super::InvoiceInfoRow;

    #[test]
    fn dto_contract_invoice_info_fields_match_select() {
        let src = include_str!("../attachment.rs");
        let aliases = select_aliases(
            function_body(src, "attachment_u2b_invoice_info"),
            "SELECT ",
            " FROM x_general_invoice",
        );
        assert_fields_match_aliases(&serialized_keys(&InvoiceInfoRow::default()), &aliases, &[]);
    }

    #[test]
    fn dto_contract_invoice_info_from_row_columns_match_fields() {
        let src = include_str!("invoice.rs");
        // 只扫 from_row 函数体：文件其它位置的注释里会出现 `row.get(...)` 字样。
        let start = src.find("fn from_row").expect("找不到 from_row");
        let rest = &src[start..];
        let end = rest.find("\n    }\n").unwrap_or(rest.len());
        let mut cols: Vec<String> = row_get_columns(&rest[..end])
            .iter()
            .map(|c| legacy_key(c))
            .collect();
        cols.sort();
        cols.dedup();
        let mut fields = serialized_keys(&InvoiceInfoRow::default());
        fields.sort();
        assert_eq!(
            fields, cols,
            "from_row 读的列（归一化后）必须与 DTO 字段一致"
        );
    }

    #[test]
    fn dto_contract_invoice_info_null_semantics() {
        // 文本列 NULL → ""；amount 非有限数 → 0（legacy 手写映射的语义）。
        let v = serde_json::to_value(InvoiceInfoRow::default()).expect("DTO 必须可序列化");
        assert_eq!(v["id"], serde_json::json!(""));
        assert_eq!(v["amount"], serde_json::json!(0));
        assert_eq!(
            serde_json::Number::from_f64(f64::NAN).unwrap_or_else(|| serde_json::Number::from(0)),
            serde_json::Number::from(0)
        );
    }
}
