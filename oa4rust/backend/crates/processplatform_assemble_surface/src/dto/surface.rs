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

/// `/surface/preview/:id` 的响应行（计算字段 DTO）。
///
/// 两个字段的来源不同，与 legacy 手写 map 严格一致：
/// - `id` 取自**行**的 `id` 列；
/// - `preview_url` 用的是**路径参数** id（`format!("/preview/{}", id)`）。
///
/// 在 `WHERE id = $1` 下二者相等，但契约按来源分别断言，不合并成一个来源。
/// 键名是 legacy 的 snake_case（`preview_url`），不是 camelCase。
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SurfacePreviewRow {
    pub id: String,
    pub preview_url: String,
    pub html: Value,
}

impl SurfacePreviewRow {
    /// 对应 `SELECT id, content, creator FROM x_process_surface WHERE id = $1`：
    /// 只消费 `id` 与 `content`，`creator` 供鉴权、不对外；name/category 从不读，已收敛。
    pub(crate) fn from_row(row: &Row, path_id: &str) -> Self {
        Self {
            // id 是 PRIMARY KEY，非空；与 legacy `row.get("id")` 推断为 String 一致。
            id: row.get("id"),
            preview_url: format!("/preview/{}", path_id),
            html: surface_preview_html(row.get::<_, Option<String>>("content")),
        }
    }
}

/// `content` 是 JSON 文本：取 `html` 字段；解析失败/无该字段时用 legacy 的固定占位。
fn surface_preview_html(raw: Option<String>) -> Value {
    let placeholder = || Value::String("<div>Process Platform Preview</div>".to_string());
    raw.and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .map(|v| v.get("html").cloned().unwrap_or_else(placeholder))
        .unwrap_or_else(placeholder)
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, assert_legacy_null_semantics, function_body, select_aliases,
        serialized_keys,
    };

    use super::{
        SurfaceDetail, SurfaceListRow, SurfacePreviewRow, surface_content, surface_preview_html,
    };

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

    // preview 只消费 id/content（creator 供鉴权，不进响应）；name/category 从不读，
    // 收敛掉这两列。契约：SELECT 恰好是 id/content/creator，DTO 键集不变。
    #[test]
    fn dto_contract_surface_preview_select_is_narrow() {
        let src = include_str!("../surface.rs");
        let aliases = select_aliases(
            function_body(src, "preview_surface"),
            "SELECT ",
            " FROM x_process_surface WHERE id = $1",
        );
        assert_eq!(
            aliases,
            vec!["id", "content", "creator"],
            "preview 投影必须是 id/content/creator；name/category 从未被读，不得回退成宽投影"
        );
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

    #[test]
    fn dto_contract_surface_preview_shape() {
        let fields = serialized_keys(&SurfacePreviewRow::default());
        assert_eq!(
            fields,
            vec!["html", "id", "preview_url"],
            "键集必须与 legacy 完全一致"
        );
        assert_eq!(
            surface_preview_html(None),
            serde_json::json!("<div>Process Platform Preview</div>")
        );
        assert_eq!(
            surface_preview_html(Some("not json".to_string())),
            serde_json::json!("<div>Process Platform Preview</div>")
        );
        assert_eq!(
            surface_preview_html(Some(r#"{"html":{"a":1}}"#.to_string())),
            serde_json::json!({"a": 1})
        );
        assert_eq!(
            surface_preview_html(Some(r#"{"other":1}"#.to_string())),
            serde_json::json!("<div>Process Platform Preview</div>")
        );
    }
}
