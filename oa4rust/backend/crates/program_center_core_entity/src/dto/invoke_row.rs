// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_cte_invoke 的 6 键行 DTO（id/name/alias/category/validated/creatorPerson）。
//!
//! 对应 handlers/invoke.rs 中 invoke_list / invoke_create / invoke_update 三处
//! 逐字相同的 Map::from_iter 手写映射（invoke_delete 是 {id} 回执）。
//!
//! 数据源是 SeaORM `Model`：没有手写 SELECT 投影。
//! NULL 语义：文本字段非 Option `String` → 默认 `""`；`validated` 是 `bool` → 默认 `false`；
//! `deleted_at` 只在 WHERE 用，不进 DTO。

use crate::entities::cte_invoke::Model;

#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvokeRow {
    pub id: String,
    pub name: String,
    pub alias: String,
    pub category: String,
    pub validated: bool,
    pub creator_person: String,
}

impl InvokeRow {
    pub(crate) fn from_model(m: &Model) -> Self {
        Self {
            id: m.id.clone(),
            name: m.name.clone(),
            alias: m.alias.clone(),
            category: m.category.clone(),
            validated: m.validated,
            creator_person: m.creator_person.clone(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract_support::{
        assert_one_from_model_per_handler, entity_columns, from_model_fields, json_keys, set,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("invoke_row.rs");
    const H_SRC: &str = include_str!("../handlers/invoke.rs");
    const E_SRC: &str = include_str!("../entities/cte_invoke.rs");
    const FUNCS: [(&str, &str); 3] = [
        ("invoke_list", "m"),
        ("invoke_create", "&model"),
        ("invoke_update", "&updated"),
    ];
    const KEYS: [&str; 6] = [
        "alias",
        "category",
        "creatorPerson",
        "id",
        "name",
        "validated",
    ];
    const FIELDS: [&str; 6] = [
        "alias",
        "category",
        "creator_person",
        "id",
        "name",
        "validated",
    ];

    #[test]
    fn dto_contract_invoke_keys() {
        assert_eq!(json_keys(&InvokeRow::default()), set(&KEYS));
    }

    #[test]
    fn dto_contract_invoke_from_model_fields() {
        assert_eq!(from_model_fields(DTO_SRC), set(&FIELDS));
    }

    #[test]
    fn dto_contract_invoke_covers_entity_columns() {
        assert_eq!(set(&FIELDS), entity_columns(E_SRC));
    }

    #[test]
    fn dto_contract_invoke_null_semantics() {
        assert_eq!(
            serde_json::to_value(InvokeRow::default()).expect("可序列化"),
            serde_json::json!({"id": "", "name": "", "alias": "", "category": "", "validated": false, "creatorPerson": ""})
        );
    }

    #[test]
    fn dto_contract_invoke_handlers_use_dto() {
        assert_one_from_model_per_handler(H_SRC, &FUNCS, "InvokeRow");
    }
}
