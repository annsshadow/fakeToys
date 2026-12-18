// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `PP_C_DRAFT` 单行 DTO（`draft_id` 的响应）。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;
use serde_json::Value;

/// 草稿详情的对外 JSON。
///
/// 键集与 legacy 手写 `Map::from_iter` 一致；文本列 NULL → ""，
/// `data` 是 `xdata` 的 JSON 文本：能解析就下发对象，解析失败/为 NULL 时
/// 沿用 legacy 的空对象 `{}`（不是 null，也不是 500）。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftRow {
    pub id: String,
    pub create_time: String,
    pub update_time: String,
    pub data: Value,
    pub title: String,
    pub process: String,
    pub process_name: String,
}

impl Default for DraftRow {
    fn default() -> Self {
        Self {
            id: String::new(),
            create_time: String::new(),
            update_time: String::new(),
            // 与 from_row 对 NULL/坏 JSON 的语义一致：空对象（serde_json::Value
            // 的 Default 是 Null，会与运行时行为不符）。
            data: Value::Object(serde_json::Map::new()),
            title: String::new(),
            process: String::new(),
            process_name: String::new(),
        }
    }
}

impl DraftRow {
    /// 对应 `SELECT xid, xtitle, xprocess, "xprocessName", "xcreateTime",
    /// "xupdateTime", "xdata" FROM PP_C_DRAFT WHERE xid = $1`。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("xid").unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("xcreateTime")
                .unwrap_or_default(),
            update_time: row
                .get::<_, Option<String>>("xupdateTime")
                .unwrap_or_default(),
            data: row
                .get::<_, Option<String>>("xdata")
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .unwrap_or_else(|| Value::Object(serde_json::Map::new())),
            title: row.get::<_, Option<String>>("xtitle").unwrap_or_default(),
            process: row.get::<_, Option<String>>("xprocess").unwrap_or_default(),
            process_name: row
                .get::<_, Option<String>>("xprocessName")
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod draft_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, function_body, legacy_key, row_get_columns, select_aliases,
        serialized_keys,
    };

    use super::DraftRow;

    #[test]
    fn dto_contract_draft_fields_match_select() {
        let src = include_str!("../draft.rs");
        let aliases = select_aliases(
            function_body(src, "draft_id"),
            "SELECT ",
            " FROM PP_C_DRAFT",
        );
        assert_fields_match_aliases(&serialized_keys(&DraftRow::default()), &aliases, &[]);
    }

    #[test]
    fn dto_contract_draft_from_row_columns_match_fields() {
        let src = include_str!("draft.rs");
        let start = src.find("fn from_row").expect("找不到 from_row");
        let rest = &src[start..];
        let end = rest.find("\n    }\n").unwrap_or(rest.len());
        let mut cols: Vec<String> = row_get_columns(&rest[..end])
            .iter()
            .map(|c| legacy_key(c))
            .collect();
        cols.sort();
        cols.dedup();
        let mut fields = serialized_keys(&DraftRow::default());
        fields.sort();
        assert_eq!(
            fields, cols,
            "from_row 读的列（归一化后）必须与 DTO 字段一致"
        );
    }

    #[test]
    fn dto_contract_draft_null_semantics() {
        // 文本列 NULL → ""；data 无法解析时 → 空对象 {}（legacy 语义）。
        let v = serde_json::to_value(DraftRow::default()).expect("DTO 必须可序列化");
        assert_eq!(v["id"], serde_json::json!(""));
        assert_eq!(v["data"], serde_json::json!({}));
    }
}
