// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_cms_fileinfo 的 8 键行 DTO
//! （id/docId/fileId/originalName/size/contentType/uploadPerson/createTime）。
//! 对应 lib.rs 中 anonymous_fileinfo_download_document_id /
//! anonymous_fileinfo_download_document_id_stream / fileinfo_download_document_id /
//! fileinfo_id / fileinfo_id_online_info 共 5 处同形状的 Map::from_iter 手写映射。
//! 列名保持 snake_case 与 SELECT 别名一致；通过 serde rename 输出 camelCase JSON 键。
//! NULL 语义与手写代码一致：id 裸 get（NULL panic），
//! doc_id/file_id/original_name/content_type/upload_person/create_time 为 NULL→""，
//! size 为 NULL→0。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct FileInfoRow {
    pub id: String,
    #[serde(rename = "docId")]
    pub doc_id: String,
    #[serde(rename = "fileId")]
    pub file_id: String,
    #[serde(rename = "originalName")]
    pub original_name: String,
    pub size: i64,
    #[serde(rename = "contentType")]
    pub content_type: String,
    #[serde(rename = "uploadPerson")]
    pub upload_person: String,
    #[serde(rename = "createTime")]
    pub create_time: String,
}

impl FileInfoRow {
    /// 从一行 8 列（id, doc_id, file_id, original_name, size, content_type,
    /// upload_person, create_time）的 SELECT 结果构造 DTO。
    pub fn from_row(row: &Row) -> Self {
        Self {
            // 主键裸 get（推断 String），NULL 会 panic；保持与手写代码一致，不放宽为 Option。
            id: row.get::<_, String>("id"),
            doc_id: row.get::<_, Option<String>>("doc_id").unwrap_or_default(),
            file_id: row.get::<_, Option<String>>("file_id").unwrap_or_default(),
            original_name: row
                .get::<_, Option<String>>("original_name")
                .unwrap_or_default(),
            size: row.get::<_, Option<i64>>("size").unwrap_or(0),
            content_type: row
                .get::<_, Option<String>>("content_type")
                .unwrap_or_default(),
            upload_person: row
                .get::<_, Option<String>>("upload_person")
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
        assert_fields_match_aliases, function_body, row_get_columns, select_aliases,
        serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("file_info_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 5] = [
        "anonymous_fileinfo_download_document_id",
        "anonymous_fileinfo_download_document_id_stream",
        "fileinfo_download_document_id",
        "fileinfo_id",
        "fileinfo_id_online_info",
    ];

    /// serde 键（camelCase）必须与每个目标函数 SELECT 别名的归一化结果一一对应。
    #[test]
    fn dto_contract_file_info_row_fields_match_select() {
        let keys = serialized_keys(&FileInfoRow::default());
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let aliases = select_aliases(body, "SELECT ", " FROM ");
            assert!(
                body.contains("FROM x_cms_fileinfo"),
                "{name}: 首个 SELECT 必须投影 x_cms_fileinfo"
            );
            assert_fields_match_aliases(&keys, &aliases, &[]);
        }
    }

    /// from_row 只能读这 8 个真实列，漏列会运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_file_info_row_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("impl FileInfoRow")
            .expect("找不到 FileInfoRow 的实现")..];
        let from = &from[..from.find("mod dto_contract_tests").unwrap_or(from.len())];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            [
                "content_type",
                "create_time",
                "doc_id",
                "file_id",
                "id",
                "original_name",
                "size",
                "upload_person",
            ],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 逐字段 NULL 语义：文本列 NULL→""，size 列 NULL→0。
    #[test]
    fn dto_contract_file_info_row_null_semantics() {
        let v = serde_json::to_value(FileInfoRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 8, "DTO 必须恰好 8 键");
        let expected = serde_json::json!({
            "id": "",
            "docId": "",
            "fileId": "",
            "originalName": "",
            "size": 0,
            "contentType": "",
            "uploadPerson": "",
            "createTime": "",
        });
        assert_eq!(&v, &expected, "各字段 NULL 语义不符手写代码");
    }

    /// 每个目标 handler 都必须经由 FileInfoRow 输出，不再保留手写 camelCase 映射。
    #[test]
    fn dto_contract_file_info_row_handlers_use_dto() {
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let used = body.matches("FileInfoRow::from_row(").count();
            assert_eq!(
                used, 1,
                "{name}: 目标 handler 必须恰好调用 1 次 FileInfoRow::from_row"
            );
            assert!(
                !body.contains("\"originalName\".to_string()"),
                "{name}: 仍残留手写行映射"
            );
        }
    }
}
