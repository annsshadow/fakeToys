// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! group/role 的 4 键 DTO：{id, name, description, disable}。
//!
//! - 列名保持 snake_case 与 SELECT 别名一致，键名即序列化名（无需 rename）。
//! - NULL 语义与手写代码一致：description=NULL→""，disable=NULL→false。
//! - 用于 get/query_page/update 的 `from_row` 分支；delete 分支原有的裸
//!   `row.get::<bool>`（NULL→panic）语义不同，保持手写并在原处注释原因；
//!   create 分支由请求/局部变量构造，保持手写。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct GroupRoleRow {
    pub id: String,
    pub name: String,
    pub description: String,
    pub disable: bool,
}

impl GroupRoleRow {
    /// 从一行 4 列（id, name, description, disable）的 SELECT 结果构造 DTO。
    pub fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            name: row.get("name"),
            description: row
                .get::<_, Option<String>>("description")
                .unwrap_or_default(),
            disable: row.get::<_, Option<bool>>("disable").unwrap_or(false),
        }
    }

    /// 由已构造好的字段直接构造（供 create 等无 DB row 的成功分支复用 DTO 形状）。
    pub fn new(id: String, name: String, description: String, disable: bool) -> Self {
        Self {
            id,
            name,
            description,
            disable,
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{row_get_columns, serialized_keys};

    use super::*;

    const DTO_SRC: &str = include_str!("group_role.rs");

    #[test]
    fn dto_contract_group_role_keys_match_query_columns() {
        let keys = serialized_keys(&GroupRoleRow::default());
        let mut keys = keys;
        keys.sort();
        assert_eq!(keys, ["description", "disable", "id", "name"]);
    }

    #[test]
    fn dto_contract_group_role_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 GroupRoleRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(cols, ["description", "disable", "id", "name"]);
    }

    #[test]
    fn dto_contract_group_role_null_semantics() {
        let v = serde_json::to_value(GroupRoleRow::default()).expect("DTO 必须可序列化");
        let expected = serde_json::json!({
            "id": "", "name": "", "description": "", "disable": false,
        });
        assert_eq!(v, expected);
    }
}
