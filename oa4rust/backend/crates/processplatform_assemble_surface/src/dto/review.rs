// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! PP_C_REVIEW U2 检索行与过滤器选项行 DTO。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// `/review/u2/v2/search` 的响应行（11 键）。
///
/// 字段名保持 legacy 驼峰；`u2_s` 对 NULL 输出 JSON `null`，
/// 故每个字段都是 `Option<String>`（`None` ⇒ `null`），不能改成 `String`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewRow {
    pub id: Option<String>,
    pub job: Option<String>,
    pub title: Option<String>,
    pub serial: Option<String>,
    pub person: Option<String>,
    pub application: Option<String>,
    pub application_name: Option<String>,
    pub process: Option<String>,
    pub process_name: Option<String>,
    pub create_time: Option<String>,
    pub update_time: Option<String>,
}

impl ReviewRow {
    /// 与 `U2_REVIEW_SEARCH_COLS` 的列一一对应。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("xid"),
            job: row.get("xjob"),
            title: row.get("xtitle"),
            serial: row.get("xserial"),
            person: row.get("xperson"),
            application: row.get("xapplication"),
            application_name: row.get("xapplicationName"),
            process: row.get("xprocess"),
            process_name: row.get("xprocessName"),
            create_time: row.get("xcreateTime"),
            update_time: row.get("xupdateTime"),
        }
    }
}

/// `/review/u2/v2/search` 的分页 envelope（与 `u2_paged_result` 形状一致）。
///
/// 泛型参数让 `ReviewRow` 同时出现在 handler 签名里，字段清单脚本才能把行映射
/// 的列计入该 handler（背书链：DTO 字段名 → from_row 读的列 → SELECT 投影）。
///
/// 这里手写 `Serialize` 而非 derive：envelope 只是传输外壳，`count`/`data` 不是
/// 由 SELECT 列背书的业务字段；derive 会让字段清单把它们当成行 DTO 的序列化键。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReviewPage<T> {
    pub count: i64,
    pub data: Vec<T>,
}

impl<T: Serialize> Serialize for ReviewPage<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("ReviewPage", 2)?;
        state.serialize_field("count", &self.count)?;
        state.serialize_field("data", &self.data)?;
        state.end()
    }
}

/// `review_u2_filter_create_entry` 里 distinct 查询的 {name, value} 选项行。
///
/// legacy 用 `unwrap_or_default()`，NULL → `""`（不是 `null`）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct FilterValueRow {
    pub name: String,
    pub value: String,
}

impl FilterValueRow {
    pub(crate) fn from_value(v: Option<String>) -> Self {
        let value = v.unwrap_or_default();
        Self {
            name: value.clone(),
            value,
        }
    }
}

/// `review_u2_filter_create_entry` 的响应体（三个选项列表）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewFilterData<T> {
    pub application_list: Vec<T>,
    pub process_list: Vec<T>,
    pub start_time_month_list: Vec<T>,
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{legacy_key, serialized_keys};
    use crate::u2_support::U2_REVIEW_SEARCH_COLS;

    use super::{FilterValueRow, ReviewPage, ReviewRow};

    fn search_columns() -> Vec<String> {
        U2_REVIEW_SEARCH_COLS
            .split(',')
            .map(|s| s.trim().trim_matches('"').to_string())
            .collect()
    }

    #[test]
    fn dto_contract_review_row_fields_match_select() {
        let mut fields = serialized_keys(&ReviewRow::default());
        fields.sort();
        let mut expected: Vec<String> = search_columns().iter().map(|c| legacy_key(c)).collect();
        expected.sort();
        assert_eq!(
            fields, expected,
            "ReviewRow 的 serde 键必须与 U2_REVIEW_SEARCH_COLS 一一对应"
        );
    }

    #[test]
    fn dto_contract_review_row_from_row_columns_match_select() {
        let src = include_str!("review.rs");
        let from = &src[src.find("fn from_row").expect("找不到 ReviewRow::from_row")..];
        let mut cols: Vec<String> = Vec::new();
        let mut idx = 0usize;
        while let Some(rel) = from[idx..].find("row.get(\"") {
            let at = idx + rel + "row.get(\"".len();
            let close = from[at..].find('"').expect("列名字面量必须闭合");
            cols.push(from[at..at + close].to_string());
            idx = at + close + 1;
        }
        cols.sort();
        cols.dedup();
        let mut expected = search_columns();
        expected.sort();
        assert_eq!(
            cols, expected,
            "from_row 读的列必须与 U2_REVIEW_SEARCH_COLS 完全一致"
        );
    }

    #[test]
    fn dto_contract_review_row_null_maps_to_json_null() {
        let v = serde_json::to_value(ReviewRow::default()).expect("DTO 必须可序列化");
        for (k, val) in v.as_object().expect("必须是对象") {
            assert_eq!(
                val,
                &serde_json::json!(null),
                "字段 {k:?} 的 NULL 语义不是 null（legacy u2_s 要求 null，不得为空串）"
            );
        }
    }

    #[test]
    fn dto_contract_filter_value_row_null_maps_to_empty_string() {
        let v = serde_json::to_value(FilterValueRow::from_value(None)).expect("必须可序列化");
        assert_eq!(v, serde_json::json!({"name": "", "value": ""}));
        let mut keys = serialized_keys(&FilterValueRow::default());
        keys.sort();
        assert_eq!(keys, vec!["name".to_string(), "value".to_string()]);
    }

    #[test]
    fn dto_contract_review_page_preserves_paged_envelope() {
        // 分页形状必须与 u2_paged_result 一致：data={count, data:[...]}。
        let page = ReviewPage {
            count: 57,
            data: vec![ReviewRow::default()],
        };
        let v = serde_json::to_value(page).expect("必须可序列化");
        let obj = v.as_object().expect("必须是对象");
        assert_eq!(obj.len(), 2, "分页 envelope 只能有 count/data 两键");
        assert_eq!(obj["count"], serde_json::json!(57));
        assert!(obj["data"].is_array());
    }
}
