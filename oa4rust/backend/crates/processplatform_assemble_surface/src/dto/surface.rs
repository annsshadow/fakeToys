// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! PP_C_SURFACE / 流程应用表面行 DTO：列表行（7 列）与详情（8 列，content 是 JSON）。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;
use serde_json::Value;

/// `/surfaces/:category` 列表的响应行。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceListRow {
    pub id: String,
    pub name: String,
    pub category: String,
    pub version: String,
    pub creator: String,
    pub create_time: String,
    pub update_time: String,
}

impl SurfaceListRow {
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            name: row.get::<_, Option<String>>("name").unwrap_or_default(),
            category: row.get::<_, Option<String>>("category").unwrap_or_default(),
            version: row.get::<_, Option<String>>("version").unwrap_or_default(),
            creator: row.get::<_, Option<String>>("creator").unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("create_time")
                .unwrap_or_default(),
            update_time: row
                .get::<_, Option<String>>("update_time")
                .unwrap_or_default(),
        }
    }
}

/// `/surface/:id` 详情的响应行。
///
/// `content` 在库里是 jsonb 文本：能解析就下发对象，解析失败沿用 legacy 的
/// `null`（不是空对象，也不是 500）。
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceDetail {
    pub id: String,
    pub name: String,
    pub category: String,
    pub content: Value,
    pub version: String,
    pub creator: String,
    pub create_time: String,
    pub update_time: String,
}

/// 把 jsonb 文本转成下发值；坏数据 → `null`（legacy 语义）。
pub(crate) fn surface_content(raw: Option<String>) -> Value {
    raw.and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null)
}

impl SurfaceDetail {
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            name: row.get::<_, Option<String>>("name").unwrap_or_default(),
            category: row.get::<_, Option<String>>("category").unwrap_or_default(),
            content: surface_content(row.get::<_, Option<String>>("content")),
            version: row.get::<_, Option<String>>("version").unwrap_or_default(),
            creator: row.get::<_, Option<String>>("creator").unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("create_time")
                .unwrap_or_default(),
            update_time: row
                .get::<_, Option<String>>("update_time")
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, assert_legacy_null_semantics, function_body, select_aliases,
        serialized_keys,
    };

    use super::{SurfaceDetail, SurfaceListRow, surface_content};

    #[test]
    fn dto_contract_surface_list_row_fields_match_select() {
        let src = include_str!("../surface.rs");
        // SQL 字符串在源码里跨行（行尾反斜杠续行），所以终点锚在反斜杠前。
        let aliases = select_aliases(function_body(src, "list_surfaces"), "SELECT ", "\\");
        let fields = serialized_keys(&SurfaceListRow::default());
        assert_fields_match_aliases(&fields, &aliases, &[]);
    }

    #[test]
    fn dto_contract_surface_detail_fields_match_select() {
        let src = include_str!("../surface.rs");
        let aliases = select_aliases(function_body(src, "get_surface"), "SELECT ", "\\");
        let fields = serialized_keys(&SurfaceDetail::default());
        assert_fields_match_aliases(&fields, &aliases, &[]);
    }

    #[test]
    fn dto_contract_surface_list_row_null_maps_to_empty_string() {
        assert_legacy_null_semantics::<SurfaceListRow>("SurfaceListRow");
    }

    // 删除端点返回的是删除前的行快照、保存端点返回的是保存后的详情：
    // 两者复用同一对 DTO，投影一旦分叉必须变红。
    #[test]
    fn dto_contract_surface_delete_and_save_reuse_rows() {
        let src = include_str!("../surface.rs");
        let deleted = select_aliases(
            function_body(src, "delete_surface"),
            "SELECT ",
            " FROM x_process_surface WHERE id = $1",
        );
        assert_fields_match_aliases(&serialized_keys(&SurfaceListRow::default()), &deleted, &[]);
        let saved = select_aliases(function_body(src, "save_surface"), "SELECT ", "\\");
        assert_fields_match_aliases(&serialized_keys(&SurfaceDetail::default()), &saved, &[]);
    }

    // 发布端点同样复用详情 DTO：它先 UPDATE 再按 id 回读，投影分叉必须变红。
    #[test]
    fn dto_contract_surface_publish_reuses_detail() {
        let src = include_str!("../surface.rs");
        let published = select_aliases(function_body(src, "publish_surface"), "SELECT ", "\\");
        assert_fields_match_aliases(&serialized_keys(&SurfaceDetail::default()), &published, &[]);
    }

    #[test]
    fn dto_contract_surface_content_keeps_legacy_null() {
        assert_eq!(surface_content(None), serde_json::Value::Null);
        assert_eq!(
            surface_content(Some("not json".to_string())),
            serde_json::Value::Null
        );
        assert_eq!(
            surface_content(Some(r#"{"html":"<b>x</b>"}"#.to_string())),
            serde_json::json!({"html": "<b>x</b>"})
        );
    }
}
