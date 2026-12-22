// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_cms_document_cipher 的 5 键行 DTO
//! （id/docId/cipherText/personId/createTime）。
//!
//! 对应 lib.rs 中 document_cipher_publish_content /
//! document_cipher_publish_content_mockputtopost /
//! document_cipher_id_permission_read_person_person 三处逐字相同的 Map::from_iter
//! 手写映射。
//!
//! SELECT 投影恰好 5 列（id, doc_id, cipher_text, person_id, create_time::text），
//! 与 DTO 字段一一对应，无冗余列可删；收益是「同形状复用 3 处」。
//!
//! NULL 语义逐字段复刻手写代码：
//! - `id` / `doc_id`：裸 `row.get`（推断 String），NULL 会 panic；保持原样；
//! - `cipher_text` / `person_id` / `create_time`：`Option<String>` + `unwrap_or_default()`，NULL → `""`。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentCipherRow {
    pub id: String,
    pub doc_id: String,
    pub cipher_text: String,
    pub person_id: String,
    pub create_time: String,
}

impl DocumentCipherRow {
    /// 从一行 5 列（id, doc_id, cipher_text, person_id, create_time）构造。
    pub fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            doc_id: row.get("doc_id"),
            cipher_text: row
                .get::<_, Option<String>>("cipher_text")
                .unwrap_or_default(),
            person_id: row
                .get::<_, Option<String>>("person_id")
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

    const DTO_SRC: &str = include_str!("document_cipher_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 3] = [
        "document_cipher_publish_content",
        "document_cipher_publish_content_mockputtopost",
        "document_cipher_id_permission_read_person_person",
    ];

    const ALIASES: [&str; 5] = ["cipher_text", "create_time", "doc_id", "id", "person_id"];

    fn target_projection(name: &str) -> Vec<String> {
        let sets = select_aliases_all(function_body(LIB_SRC, name), "SELECT ", " FROM ");
        sets.iter()
            .find(|aliases| aliases.iter().any(|a| a == "cipher_text"))
            .unwrap_or_else(|| panic!("{name}: 找不到含 cipher_text 的数据投影，实际 {sets:?}"))
            .clone()
    }

    #[test]
    fn dto_contract_document_cipher_fields_match_select() {
        let keys = serialized_keys(&DocumentCipherRow::default());
        assert_eq!(
            keys,
            ["cipherText", "createTime", "docId", "id", "personId"]
        );
        for name in FUNCS {
            assert_fields_match_aliases(&keys, &target_projection(name), &[]);
        }
    }

    #[test]
    fn dto_contract_document_cipher_projection_is_stable() {
        let mut expected: Vec<String> = ALIASES.iter().map(|s| s.to_string()).collect();
        expected.sort();
        for name in FUNCS {
            let mut actual = target_projection(name);
            actual.sort();
            assert_eq!(actual, expected, "{name}: 投影漂移");
        }
    }

    #[test]
    fn dto_contract_document_cipher_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 DocumentCipherRow::from_row")..];
        assert_eq!(
            row_get_columns(from),
            ["cipher_text", "create_time", "doc_id", "id", "person_id"]
        );
    }

    #[test]
    fn dto_contract_document_cipher_null_semantics() {
        assert_eq!(
            serde_json::to_value(DocumentCipherRow::default()).expect("可序列化"),
            serde_json::json!({"id": "", "docId": "", "cipherText": "", "personId": "", "createTime": ""})
        );
        // 回归保护：id/doc_id 必须保持裸 get（NULL panic），不得放宽为 Option。
        let from = &DTO_SRC[DTO_SRC.find("fn from_row").expect("找不到 from_row")..];
        assert!(from.contains("id: row.get(\"id\")"));
        assert!(from.contains("doc_id: row.get(\"doc_id\")"));
    }

    #[test]
    fn dto_contract_document_cipher_handlers_use_dto() {
        assert_eq!(
            LIB_SRC.matches("DocumentCipherRow::from_row(").count(),
            FUNCS.len()
        );
        for name in FUNCS {
            assert_eq!(
                function_body(LIB_SRC, name)
                    .matches("DocumentCipherRow::from_row(")
                    .count(),
                1,
                "{name}: 必须恰好调用 1 次"
            );
        }
    }
}
