// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! person 的 6 键 DTO：{id, uniqueId, name, mobile, email, locked}，
//! SELECT 列 id,unique_id,name,mobile,email,locked。
//!
//! - 列名保持 snake_case 与 SELECT 别名一致，serde rename 输出 camelCase 键 uniqueId。
//! - NULL 语义与手写代码一致：mobile/email=NULL→""，locked=NULL→false。
//! - 用于 get/query_page/update 的 from_row 分支；delete 分支原有的裸
//!   `row.get::<bool>(locked)`（NULL→panic）语义不同，保持手写并在原处注释原因。
//! - `get` 的 xadmin 虚拟 person（含 allowDelete/distinguishedName 等动态键）
//!   不是数据库行，保持手写，见 person.rs::get 开头。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct PersonRow {
    pub id: String,
    #[serde(rename = "uniqueId")]
    pub unique_id: String,
    pub name: String,
    pub mobile: String,
    pub email: String,
    pub locked: bool,
}

impl PersonRow {
    /// 从一行 6 列（id, unique_id, name, mobile, email, locked）的 SELECT 结果构造 DTO。
    pub fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            unique_id: row.get("unique_id"),
            name: row.get("name"),
            mobile: row.get::<_, Option<String>>("mobile").unwrap_or_default(),
            email: row.get::<_, Option<String>>("email").unwrap_or_default(),
            locked: row.get::<_, Option<bool>>("locked").unwrap_or(false),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{row_get_columns, serialized_keys};

    use super::*;

    const DTO_SRC: &str = include_str!("person.rs");

    #[test]
    fn dto_contract_person_keys_match_query_columns() {
        let keys = serialized_keys(&PersonRow::default());
        let mut keys = keys;
        keys.sort();
        assert_eq!(
            keys,
            ["email", "id", "locked", "mobile", "name", "uniqueId"]
        );
    }

    #[test]
    fn dto_contract_person_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 PersonRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["email", "id", "locked", "mobile", "name", "unique_id"]
        );
    }

    #[test]
    fn dto_contract_person_null_semantics() {
        let v = serde_json::to_value(PersonRow::default()).expect("DTO 必须可序列化");
        let expected = serde_json::json!({
            "id": "", "uniqueId": "", "name": "", "mobile": "", "email": "", "locked": false,
        });
        assert_eq!(v, expected);
    }
}
