// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! FILE_FILE 列表/详情共用的 8 键行 DTO（id/name/person/referenceType/extension/length/mimeType/createTime）。
//! 对应 lib.rs 中 attachment* / file_* 共 15 处同形状的 Map::from_iter 手写映射。
//! 列名保持 snake_case 与 SQL 别名一致；通过 serde rename 输出 camelCase JSON 键。
//! NULL 语义与原手写代码一致：文本列 NULL→""，length NULL→0。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct AttachmentRow {
    pub id: String,
    pub name: String,
    pub person: String,
    #[serde(rename = "referenceType")]
    pub reference_type: String,
    pub extension: String,
    /// FILE_FILE.length 是数值列，SQL 未 cast::text；原手写代码 `Option<i64>::unwrap_or(0)`。
    pub length: i64,
    #[serde(rename = "mimeType")]
    pub mime_type: String,
    #[serde(rename = "createTime")]
    pub create_time: String,
}

impl AttachmentRow {
    /// 从一行 8 列（详情函数含额外权限辅助列 superior）的 SELECT 结果构造 DTO。
    pub fn from_row(row: &Row) -> Self {
        Self {
            // id 是主键，原手写代码用裸 `row.get("id")`（推断为 String），NULL 会 panic；
            // 这里保持同样的读法，不把 id 放宽成 Option，确保无损。
            id: row.get::<_, String>("id"),
            name: row.get::<_, Option<String>>("name").unwrap_or_default(),
            person: row.get::<_, Option<String>>("person").unwrap_or_default(),
            reference_type: row
                .get::<_, Option<String>>("reference_type")
                .unwrap_or_default(),
            extension: row
                .get::<_, Option<String>>("extension")
                .unwrap_or_default(),
            length: row.get::<_, Option<i64>>("length").unwrap_or(0),
            mime_type: row
                .get::<_, Option<String>>("mime_type")
                .unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("create_time")
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, function_body, row_get_columns, select_aliases_all,
        serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("attachment_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    // 15 处同形状手写映射：12 个列表 + 2 个详情（多一列 superior 供权限检查）+ file_* 3 处。
    const FUNCS: [&str; 15] = [
        "attachment_list_editor_owner",
        "attachment_list_folder_folderId",
        "attachment_list_share_owner",
        "attachment_list_top",
        "attachment_id",
        "attachment2_list_editor_owner",
        "attachment2_list_filter_name",
        "attachment2_list_folder_folderId",
        "attachment2_list_share_owner",
        "attachment2_list_top",
        "attachment2_list_type_page_size_size",
        "attachment2_id",
        "file_list_referencetype",
        "file_list_referencetype_referenceType_reference_reference",
        "file_id",
    ];

    /// serde 键（camelCase）必须与每个目标函数 SELECT 别名的归一化结果一一对应。
    /// 详情函数的 superior 是 require_file_read_owner 的权限辅助列，不进 JSON，故列为 aux。
    #[test]
    fn dto_contract_attachment_row_fields_match_select() {
        let keys = serialized_keys(&AttachmentRow::default());
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            assert!(!sets.is_empty(), "{name}: 未找到 SELECT 投影");
            for aliases in sets {
                assert_fields_match_aliases(&keys, &aliases, &["superior"]);
            }
        }
    }

    /// from_row 只能读这 8 个真实列，漏列会运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_attachment_row_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 AttachmentRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            [
                "create_time",
                "extension",
                "id",
                "length",
                "mime_type",
                "name",
                "person",
                "reference_type",
            ],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// legacy 对所有文本列用 unwrap_or_default → NULL 为 ""；length 数值列 NULL→0。
    #[test]
    fn dto_contract_attachment_row_null_maps_to_empty_string_or_zero() {
        let v = serde_json::to_value(AttachmentRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 8, "DTO 必须恰好 8 键");
        for (k, val) in obj {
            let expected = if k == "length" {
                serde_json::json!(0)
            } else {
                serde_json::json!("")
            };
            assert_eq!(val, &expected, "字段 {k:?} 的 NULL 语义不符legacy");
        }
    }
}
