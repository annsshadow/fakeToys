// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_application 的 7 键行 DTO
//! （id/name/category/subCategory/version/publisher/creatorPerson）。
//!
//! 对应 handlers/application.rs 中 application_list / application_create /
//! application_update 三处逐字相同的 Map::from_iter 手写映射（`application_delete`
//! 是单键回执，不属行族）。
//!
//! 数据源是 SeaORM `Model`，不是裸 SQL Row：`Entity::find()` 取的是实体全列，
//! 没有可手写的 SELECT 投影，因此契约测试钉的是「serde 键 == 手写键字面量」与
//! 「from_model 读的模型字段 == DTO 字段」。
//!
//! NULL 语义：7 个字段都是实体里的非 Option `String`，`Default` 序列化为 `""`；
//! `deleted_at` 是可空列，但只在 WHERE 里用，不进 DTO。

use crate::entities::application::Model;

#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationRow {
    pub id: String,
    pub name: String,
    pub category: String,
    pub sub_category: String,
    pub version: String,
    pub publisher: String,
    pub creator_person: String,
}

impl ApplicationRow {
    /// 从 x_application 的一行模型构造；只读 DTO 声明的字段。
    #[allow(dead_code)] // 临时：先拿 RED
    pub(crate) fn from_model(m: &Model) -> Self {
        Self {
            id: m.id.clone(),
            name: m.name.clone(),
            category: m.category.clone(),
            sub_category: m.sub_category.clone(),
            version: m.version.clone(),
            publisher: m.publisher.clone(),
            creator_person: m.creator_person.clone(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use std::collections::BTreeSet;

    use super::*;

    const DTO_SRC: &str = include_str!("application_row.rs");
    const APP_SRC: &str = include_str!("../handlers/application.rs");

    /// 三处同形映射（`application_delete` 是 {id} 回执，不在内）。
    const FUNCS: [&str; 3] = [
        "application_list",
        "application_create",
        "application_update",
    ];

    const KEYS: [&str; 7] = [
        "category",
        "creatorPerson",
        "id",
        "name",
        "publisher",
        "subCategory",
        "version",
    ];

    fn handler_body(name: &str) -> &'static str {
        let needle = format!("async fn {name}(");
        let start = APP_SRC
            .find(&needle)
            .unwrap_or_else(|| panic!("源码中找不到函数 {name}"));
        let rest = &APP_SRC[start..];
        let end = rest[1..]
            .find("\npub async fn ")
            .map(|i| i + 1)
            .unwrap_or(rest.len());
        &rest[..end]
    }

    /// 取「模型字段读取」：任何 `<recv>.<field>.clone()` 的字段名。
    /// 三个 handler 的接收者分别是 `m` / `model` / `updated`，不能只认 `m.`。
    fn model_fields(block: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut idx = 0;
        while let Some(i) = block[idx..].find(".clone()") {
            let at = idx + i;
            if let Some(dot) = block[..at].rfind('.') {
                let name: String = block[dot + 1..at]
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if !name.is_empty() {
                    out.insert(name);
                }
            }
            idx = at + ".clone()".len();
        }
        out
    }
    fn dto_keys() -> BTreeSet<String> {
        serde_json::to_value(ApplicationRow::default())
            .expect("DTO 必须可序列化")
            .as_object()
            .expect("DTO 序列化为对象")
            .keys()
            .cloned()
            .collect()
    }

    fn dto_fields() -> BTreeSet<String> {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_model")
            .expect("找不到 ApplicationRow::from_model")..];
        model_fields(from)
    }

    #[test]
    fn dto_contract_application_keys_match_map_literals() {
        // SeaORM 族没有 SELECT 字面量：KEYS 就是 legacy 手写映射的键集（与实体列同源，
        // 另由 covers_entity_columns 对拍）。这里再钉住三处调用的接收者。
        let expected: BTreeSet<String> = KEYS.iter().map(|s| s.to_string()).collect();
        assert_eq!(dto_keys(), expected);
        for (name, arg) in [
            ("application_list", "m"),
            ("application_create", "&model"),
            ("application_update", "&updated"),
        ] {
            assert!(
                handler_body(name).contains(&format!("ApplicationRow::from_model({arg})")),
                "{name}: 必须用 {arg} 构造 DTO"
            );
        }
    }

    #[test]
    fn dto_contract_application_from_model_fields_match() {
        // 模型字段是 snake_case（sub_category / creator_person），JSON 键是驼峰；
        // 这里比的是**模型字段**，键名的驼峰映射由 keys_match_map_literals 钉住。
        let expected: BTreeSet<String> = [
            "id",
            "name",
            "category",
            "sub_category",
            "version",
            "publisher",
            "creator_person",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            dto_fields(),
            expected,
            "from_model 读的字段必须与 DTO 字段一致"
        );
    }
    #[test]
    fn dto_contract_application_null_semantics() {
        let v = serde_json::to_value(ApplicationRow::default()).expect("DTO 必须可序列化");
        assert_eq!(
            &v,
            &serde_json::json!({
                "id": "", "name": "", "category": "", "subCategory": "",
                "version": "", "publisher": "", "creatorPerson": "",
            }),
            "非 Option 字段的 NULL 语义必须是空串"
        );
    }

    #[test]
    fn dto_contract_application_covers_entity_columns() {
        let entity = include_str!("../entities/application.rs");
        // 只收 `pub <col>: <type>` 的字段行（`pub enum Relation {}` 之类不算列）。
        let columns: BTreeSet<String> = entity
            .lines()
            .filter_map(|l| l.trim().strip_prefix("pub "))
            .filter_map(|rest| rest.split_once(':'))
            .map(|(name, _)| name.trim().to_string())
            .filter(|c| c != "deleted_at")
            .collect();
        assert_eq!(
            dto_fields(),
            columns,
            "DTO 字段必须覆盖实体全部业务列（不含 deleted_at）"
        );
    }

    #[test]
    fn dto_contract_application_handlers_use_dto() {
        assert_eq!(
            APP_SRC.matches("ApplicationRow::from_model(").count(),
            FUNCS.len()
        );
        for name in FUNCS {
            assert_eq!(
                handler_body(name)
                    .matches("ApplicationRow::from_model(")
                    .count(),
                1,
                "{name}: 必须恰好调用 1 次"
            );
            assert!(
                !handler_body(name).contains("Value::String(m.id.clone())"),
                "{name}: 仍有手写映射"
            );
        }
    }
}
