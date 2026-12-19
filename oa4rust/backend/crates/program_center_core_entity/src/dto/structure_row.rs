// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_cte_structure 的 6 键行 DTO（id/name/type/storage/length/description）。
//!
//! 对应 handlers/structure.rs 中 structure_list / structure_create / structure_update
//! 三处逐字相同的 Map::from_iter 手写映射（structure_delete 是 {id} 回执）。
//!
//! 数据源是 SeaORM `Model`：没有手写 SELECT 投影。
//!
//! 两处**派生值**（手写代码原本就这样，逐字保留）：
//! - `type` ← `m.extension.clone().unwrap_or_default()`（可空列，NULL → `""`）；
//! - `length` ← `serde_json::Number::from(m.length.unwrap_or(0))`（可空 BIGINT，NULL → `0`，JSON 数字）。
//!
//! 其余：`id` / `name` / `storage` / `description` 是非 Option `String` → 默认 `""`；
//! `deleted_at` 只在 WHERE 用，不进 DTO。

use crate::entities::cte_structure::Model;

#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StructureRow {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub file_type: String,
    pub storage: String,
    pub length: i64,
    pub description: String,
}

impl StructureRow {
    pub(crate) fn from_model(m: &Model) -> Self {
        Self {
            id: m.id.clone(),
            name: m.name.clone(),
            file_type: m.extension.clone().unwrap_or_default(),
            storage: m.storage.clone(),
            length: m.length.unwrap_or(0),
            description: m.description.clone(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract_support::{
        assert_one_from_model_per_handler, entity_columns, from_model_fields, json_keys, set,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("structure_row.rs");
    const H_SRC: &str = include_str!("../handlers/structure.rs");
    const E_SRC: &str = include_str!("../entities/cte_structure.rs");
    const FUNCS: [(&str, &str); 3] = [
        ("structure_list", "m"),
        ("structure_create", "&model"),
        ("structure_update", "&updated"),
    ];
    const KEYS: [&str; 6] = ["description", "id", "length", "name", "storage", "type"];
    const FIELDS: [&str; 6] = [
        "description",
        "extension",
        "id",
        "length",
        "name",
        "storage",
    ];

    #[test]
    fn dto_contract_structure_keys() {
        assert_eq!(json_keys(&StructureRow::default()), set(&KEYS));
    }

    #[test]
    fn dto_contract_structure_from_model_fields() {
        assert_eq!(from_model_fields(DTO_SRC), set(&FIELDS));
    }

    #[test]
    fn dto_contract_structure_covers_entity_columns() {
        assert_eq!(set(&FIELDS), entity_columns(E_SRC));
    }

    #[test]
    fn dto_contract_structure_null_semantics() {
        // extension NULL → ""；length NULL → 0（数字）。两者都是手写代码的原语义。
        assert_eq!(
            serde_json::to_value(StructureRow::default()).expect("可序列化"),
            serde_json::json!({"id": "", "name": "", "type": "", "storage": "", "length": 0, "description": ""})
        );
        let v = serde_json::to_value(StructureRow::default()).expect("可序列化");
        assert!(v["length"].is_number(), "length 必须是 JSON 数字");
    }

    #[test]
    fn dto_contract_structure_handlers_use_dto() {
        assert_one_from_model_per_handler(H_SRC, &FUNCS, "StructureRow");
    }
}
