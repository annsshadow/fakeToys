// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! file_file 的 6 键摘要行 DTO
//! （id/name/person/referenceType/extension/length）。
//!
//! 对应 lib.rs 中三处同形状的 Map::from_iter 手写映射（接收者分别是 `m`、`m`、`model`）。
//!
//! 数据源是 SeaORM `Model`：`Entity::find()` 取实体全列，没有手写 SELECT 投影。
//! 本端点只暴露 6 列；实体另有 `reference_id` / `mime_type` / `create_time` /
//! `update_time` / `deleted_at` 5 列**不在本端点响应里**（历史契约如此，本轮不改）。
//!
//! NULL 语义：`id`/`name`/`person`/`reference_type` 是非 Option `String` → 默认 `""`；
//! `extension` 可空 → `Option<String>.unwrap_or_default()`（NULL → `""`）；
//! `length` 是非 Option `i64` → JSON 数字（默认 `0`）。

use crate::entities::file_file::Model;

#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSummaryRow {
    pub id: String,
    pub name: String,
    pub person: String,
    pub reference_type: String,
    pub extension: String,
    pub length: i64,
}

impl FileSummaryRow {
    pub(crate) fn from_model(m: &Model) -> Self {
        Self {
            id: m.id.clone(),
            name: m.name.clone(),
            person: m.person.clone(),
            reference_type: m.reference_type.clone(),
            extension: m.extension.clone().unwrap_or_default(),
            length: m.length,
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use std::collections::BTreeSet;

    use super::*;

    const DTO_SRC: &str = include_str!("file_summary_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");
    const E_SRC: &str = include_str!("../entities/file_file.rs");

    /// (接收者) 依次对应三处映射。
    /// (接收者) 依次对应三处映射。
    const FUNCS: [(&str, &str); 3] = [("m", "m"), ("m", "m"), ("model", "model")];

    const KEYS: [&str; 6] = [
        "extension",
        "id",
        "length",
        "name",
        "person",
        "referenceType",
    ];

    /// 实体里存在、但本端点刻意不暴露的列（历史契约）。
    const UNMAPPED: [&str; 5] = [
        "create_time",
        "deleted_at",
        "mime_type",
        "reference_id",
        "update_time",
    ];

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn from_model_fields(dto_src: &str) -> BTreeSet<String> {
        let impl_src = &dto_src[..dto_src.find("#[cfg(test)]").unwrap_or(dto_src.len())];
        let from = &impl_src[impl_src.find("fn from_model").expect("找不到 from_model")..];
        let mut out = BTreeSet::new();
        let mut rest = from;
        while let Some(i) = rest.find("m.") {
            let tail = &rest[i + 2..];
            let name: String = tail
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                out.insert(name);
            }
            rest = tail;
        }
        out
    }

    fn entity_columns() -> BTreeSet<String> {
        E_SRC
            .lines()
            .filter_map(|l| l.trim().strip_prefix("pub "))
            .filter_map(|rest| rest.split_once(':'))
            .map(|(name, _)| name.trim().to_string())
            .collect()
    }

    #[test]
    fn dto_contract_file_summary_keys() {
        let keys: BTreeSet<String> = serde_json::to_value(FileSummaryRow::default())
            .expect("可序列化")
            .as_object()
            .expect("对象")
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys, set(&KEYS));
    }

    #[test]
    fn dto_contract_file_summary_from_model_fields() {
        assert_eq!(
            from_model_fields(DTO_SRC),
            set(&[
                "id",
                "name",
                "person",
                "reference_type",
                "extension",
                "length"
            ])
        );
    }

    #[test]
    fn dto_contract_file_summary_covers_mapped_entity_columns() {
        // 不是「任意子集」：实体列必须恰好 = DTO 字段 ∪ 已声明的不暴露列。
        let mut expected = from_model_fields(DTO_SRC);
        expected.extend(set(&UNMAPPED));
        assert_eq!(entity_columns(), expected);
    }

    #[test]
    fn dto_contract_file_summary_null_semantics() {
        let v = serde_json::to_value(FileSummaryRow::default()).expect("可序列化");
        assert_eq!(
            v,
            serde_json::json!({"id": "", "name": "", "person": "", "referenceType": "", "extension": "", "length": 0})
        );
        assert!(v["length"].is_number(), "length 必须是 JSON 数字");
    }

    #[test]
    fn dto_contract_file_summary_handlers_use_dto() {
        assert_eq!(
            LIB_SRC.matches("FileSummaryRow::from_model(").count(),
            FUNCS.len()
        );
        // 两处列表用 `m`，一处创建回显用 `&model`：逐个计数，不靠全局唯一性。
        for (needle, want) in [
            ("FileSummaryRow::from_model(m)", 2usize),
            ("FileSummaryRow::from_model(&model)", 1usize),
        ] {
            assert_eq!(LIB_SRC.matches(needle).count(), want, "{needle} 次数不符");
        }
    }
}
