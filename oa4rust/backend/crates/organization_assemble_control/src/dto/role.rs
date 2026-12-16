// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 角色行 DTO：`{id, name, description, creator, createTime}` 五键。
//!
//! role 族 13 个端点中有 11 个用完全相同的手写 `Map::from_iter` 映射这五个键；
//! SELECT 恰好取 `id, name, description, creator, create_time::text` 五列，
//! 投影已是最小集（无冗余列可收窄）。统一到本 DTO 后仅消除手写映射，
//! 键名与 NULL 语义仍与 legacy 完全一致（NULL → `""`）。
//!
//! 另两个 role 函数保持原样：`role_flag_mockdeletetoget` 对其它可空列用裸
//! `row.get`（NULL 会 panic，非 NULL→""）；`role_list_group_groupFlag` 走 JOIN
//! 且对所有列用 `Option` 读法（NULL 语义不同）。二者均非纯标准读法，不硬转。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 角色行。字段名保持 legacy 驼峰；可空文本列用 `String`，NULL 输出 `""`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleRow {
    pub id: String,
    pub name: String,
    pub description: String,
    pub creator: String,
    pub create_time: String,
}

impl RoleRow {
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            name: row.get::<_, Option<String>>("name").unwrap_or_default(),
            description: row
                .get::<_, Option<String>>("description")
                .unwrap_or_default(),
            creator: row.get::<_, Option<String>>("creator").unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("create_time")
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, assert_legacy_null_semantics, function_body, row_get_columns,
        select_aliases_all, serialized_keys,
    };

    use super::RoleRow;

    const DTO_SRC: &str = include_str!("role.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    // 11 个标准读法函数（2 单行 + 9 列表），全部序列化同一五键形状。
    const SINGLE: [&str; 2] = [
        "organization_assemble_control_role_flag",
        "role_flag_mockputtopost",
    ];
    const LIST: [&str; 9] = [
        "organization_assemble_control_role_list_flag_next_count",
        "role_list_like_mockputtopost",
        "role_list_like_pinyin",
        "role_list_like_pinyin_mockputtopost",
        "role_list_pinyininitial",
        "role_list_pinyininitial_mockputtopost",
        "role_list_flag_prev_count",
        "role_list_person_personFlag",
        "role_list_like",
    ];

    /// serde 键必须与每个目标函数的 SELECT 别名一一对应。
    #[test]
    fn dto_contract_role_row_fields_match_select() {
        let keys = serialized_keys(&RoleRow::default());
        for name in SINGLE.iter().chain(LIST.iter()) {
            let body = function_body(LIB_SRC, name);
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            assert!(!sets.is_empty(), "{name}: 未找到 SELECT 投影");
            for aliases in sets {
                assert_fields_match_aliases(&keys, &aliases, &[]);
            }
        }
    }

    /// from_row 只能读这五个真实列，漏列会在运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_role_row_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 RoleRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["create_time", "creator", "description", "id", "name"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// legacy 对所有列用 `unwrap_or_default`：NULL 序列化为空串而非 null。
    #[test]
    fn dto_contract_role_row_null_maps_to_empty_string() {
        assert_legacy_null_semantics::<RoleRow>("RoleRow");
    }
}
