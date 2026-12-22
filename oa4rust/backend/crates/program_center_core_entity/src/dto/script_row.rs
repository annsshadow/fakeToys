// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_script 的 5 键行 DTO（id/name/alias/validated/creatorPerson）。
//!
//! 对应 handlers/script.rs 中 script_list / script_create / script_update 三处
//! 逐字相同的 Map::from_iter 手写映射（script_delete 是 {id} 回执）。
//!
//! 数据源是 SeaORM `Model`：实体全列由 `Entity::find()` 取，没有手写 SELECT 投影。
//!
//! NULL 语义：4 个文本字段是非 Option `String` → 默认 `""`；`validated` 是 `bool` → 默认 `false`；
//! `deleted_at` 可空但只在 WHERE 用，不进 DTO。

use crate::entities::script::Model;

#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptRow {
    pub id: String,
    pub name: String,
    pub alias: String,
    pub validated: bool,
    pub creator_person: String,
}

impl ScriptRow {
    pub(crate) fn from_model(m: &Model) -> Self {
        Self {
            id: m.id.clone(),
            name: m.name.clone(),
            alias: m.alias.clone(),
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

    const DTO_SRC: &str = include_str!("script_row.rs");
    const H_SRC: &str = include_str!("../handlers/script.rs");
    const E_SRC: &str = include_str!("../entities/script.rs");
    const FUNCS: [(&str, &str); 3] = [
        ("script_list", "m"),
        ("script_create", "&model"),
        ("script_update", "&updated"),
    ];
    const KEYS: [&str; 5] = ["alias", "creatorPerson", "id", "name", "validated"];
    const FIELDS: [&str; 5] = ["alias", "creator_person", "id", "name", "validated"];

    #[test]
    fn dto_contract_script_keys() {
        assert_eq!(json_keys(&ScriptRow::default()), set(&KEYS));
    }

    #[test]
    fn dto_contract_script_from_model_fields() {
        assert_eq!(from_model_fields(DTO_SRC), set(&FIELDS));
    }

    #[test]
    fn dto_contract_script_covers_entity_columns() {
        assert_eq!(set(&FIELDS), entity_columns(E_SRC));
    }

    #[test]
    fn dto_contract_script_null_semantics() {
        assert_eq!(
            serde_json::to_value(ScriptRow::default()).expect("可序列化"),
            serde_json::json!({"id": "", "name": "", "alias": "", "validated": false, "creatorPerson": ""})
        );
    }

    #[test]
    fn dto_contract_script_handlers_use_dto() {
        assert_one_from_model_per_handler(H_SRC, &FUNCS, "ScriptRow");
    }
}
