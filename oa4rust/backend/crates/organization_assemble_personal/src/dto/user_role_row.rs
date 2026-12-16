// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_org_role 角色列表的 2 键行 DTO（id/name）。
//! 对应 lib.rs 中 user_role_list 的 roles 行 Map::from_iter 手写映射。
//! 列名与 SELECT 别名一致；NULL 语义与手写代码一致：id/name 均 NULL→""。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct UserRoleRow {
    pub id: String,
    pub name: String,
}

impl UserRoleRow {
    /// 从一行 2 列（id, name）的 SELECT 结果构造 DTO。
    pub fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            name: row.get::<_, Option<String>>("name").unwrap_or_default(),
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

    const DTO_SRC: &str = include_str!("user_role_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    /// serde 键必须与 user_role_list 的 SELECT 别名一一对应。
    #[test]
    fn dto_contract_user_role_fields_match_select() {
        let keys = serialized_keys(&UserRoleRow::default());
        let body = function_body(LIB_SRC, "user_role_list");
        let aliases = select_aliases(body, "SELECT ", " FROM ");
        assert_fields_match_aliases(&keys, &aliases, &[]);
    }

    /// from_row 只能读这 2 个真实列。
    #[test]
    fn dto_contract_user_role_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 UserRoleRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["id", "name"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 逐字段 NULL 语义：id/name NULL→""。
    #[test]
    fn dto_contract_user_role_null_semantics() {
        let v = serde_json::to_value(UserRoleRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 2, "DTO 必须恰好 2 键");
        assert_eq!(
            &v,
            &serde_json::json!({ "id": "", "name": "" }),
            "各字段 NULL 语义不符手写代码"
        );
    }
}
