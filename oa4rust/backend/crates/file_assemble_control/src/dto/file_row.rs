// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! FILE_FILE 6 键列表行 DTO（id/name/person/referenceType/extension/length）。
//! 对应 lib.rs 中 complex_top、file_list_* 分页与 share_list_* 共 8 处同形状的 Map::from_iter 手写映射。
//! 列名保持 snake_case 与 SELECT 投影一致；通过 serde rename 输出 camelCase JSON 键。
//! NULL 语义与原手写代码一致：文本列 NULL→""，length NULL→0。
//! 带 mimeType/createTime 的 8 键行属于 AttachmentRow，不在此列。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct FileRow {
    pub id: String,
    pub name: String,
    pub person: String,
    #[serde(rename = "referenceType")]
    pub reference_type: String,
    pub extension: String,
    /// FILE_FILE.length 是数值列，SQL 未 cast::text；原手写代码 `Option<i64>::unwrap_or(0)`。
    pub length: i64,
}

impl FileRow {
    /// 从一行 6 列（id/name/person/reference_type/extension/length）的 SELECT 结果构造 DTO。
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
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, function_body, row_get_columns, select_aliases,
        serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("file_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    // 8 处同形状手写映射：complex_top 1 处 + file_list_* 5 处 + share_list_* 2 处。
    // 不含 8 键 AttachmentRow 系列，也不含 recycle_list / share_list / share_list_my 等带额外列的行。
    const FUNCS: [&str; 8] = [
        "complex_top",
        "file_list_unused_referencetype_cmsdocument_manage",
        "file_list_id_next_count",
        "file_list_id_next_count_referencetype_referenceType",
        "file_list_id_prev_count",
        "file_list_id_prev_count_referencetype_referenceType",
        "share_list_att_share_shareId_folder_folderId",
        "share_list_my2_shareType_fileType",
    ];

    const FILE_SELECT: &str =
        "SELECT id, name, person, reference_type, extension, length FROM FILE_FILE";

    /// serde 键（camelCase）必须与每个目标函数 FILE_FILE 的 SELECT 别名归一化结果一一对应。
    #[test]
    fn dto_contract_file_row_fields_match_select() {
        let keys = serialized_keys(&FileRow::default());
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let at = body
                .find(FILE_SELECT)
                .unwrap_or_else(|| panic!("{name}: 未找到 FILE_FILE 6 列 SELECT 投影"));
            let aliases = select_aliases(&body[at..], "SELECT ", " FROM ");
            assert_fields_match_aliases(&keys, &aliases, &[]);
        }
    }

    /// from_row 只能读这 6 个真实列，漏列会运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_file_row_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 FileRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            [
                "extension",
                "id",
                "length",
                "name",
                "person",
                "reference_type"
            ],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// legacy 对文本列用 unwrap_or_default → NULL 为 ""；length 数值列 NULL→0。
    #[test]
    fn dto_contract_file_row_null_maps_to_empty_string_or_zero() {
        let v = serde_json::to_value(FileRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 6, "DTO 必须恰好 6 键");
        for (k, val) in obj {
            let expected = if k == "length" {
                serde_json::json!(0)
            } else {
                serde_json::json!("")
            };
            assert_eq!(val, &expected, "字段 {k:?} 的 NULL 语义不符 legacy");
        }
    }

    /// 8 个 handler 必须经由 FileRow 序列化，不再各自手写 camelCase 键。
    /// 旧实现每个函数体内都有 `"referenceType".to_string()` 的手写 Map，本断言会红。
    #[test]
    fn dto_contract_file_row_handlers_use_dto_instead_of_handwritten_map() {
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            assert!(
                body.contains("serde_json::to_value(FileRow::from_row(row))"),
                "{name}: 未通过 FileRow::from_row 序列化"
            );
            assert!(
                !body.contains("\"referenceType\".to_string()"),
                "{name}: 仍在手写 FILE_FILE 6 键 Map"
            );
        }
    }
}
