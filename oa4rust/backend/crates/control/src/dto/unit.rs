// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! unit 的 4 键 DTO：{id, name, parentId, level}，SELECT 列 id,name,parent_id,level。
//!
//! - 列名保持 snake_case 与 SELECT 别名一致，serde rename 输出 camelCase 键 parentId。
//! - NULL 语义与手写代码一致：parent_id=NULL→""；level 为 NOT NULL（schema 见
//!   migrations/001_create_auth_tables.sql），原手写即裸 i32 read。
//! - 用于 get/list/query_page/update/delete 的 from_row 分支；
//!   create 分支由请求/局部变量构造，保持手写。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct UnitRow {
    pub id: String,
    pub name: String,
    #[serde(rename = "parentId")]
    pub parent_id: String,
    pub level: i32,
}

impl UnitRow {
    /// 从一行 4 列（id, name, parent_id, level）的 SELECT 结果构造 DTO。
    pub fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            name: row.get("name"),
            parent_id: row
                .get::<_, Option<String>>("parent_id")
                .unwrap_or_default(),
            level: row.get("level"),
        }
    }

    /// 由已构造好的字段直接构造（供 create 等无 DB row 的成功分支复用 DTO 形状）。
    pub fn new(id: String, name: String, parent_id: String, level: i32) -> Self {
        Self {
            id,
            name,
            parent_id,
            level,
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{row_get_columns, serialized_keys};

    use super::*;

    const DTO_SRC: &str = include_str!("unit.rs");

    #[test]
    fn dto_contract_unit_keys_match_query_columns() {
        let keys = serialized_keys(&UnitRow::default());
        let mut keys = keys;
        keys.sort();
        assert_eq!(keys, ["id", "level", "name", "parentId"]);
    }

    #[test]
    fn dto_contract_unit_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 UnitRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(cols, ["id", "level", "name", "parent_id"]);
    }

    #[test]
    fn dto_contract_unit_null_semantics() {
        let v = serde_json::to_value(UnitRow::default()).expect("DTO 必须可序列化");
        let expected = serde_json::json!({
            "id": "", "name": "", "parentId": "", "level": 0,
        });
        assert_eq!(v, expected);
    }
}
