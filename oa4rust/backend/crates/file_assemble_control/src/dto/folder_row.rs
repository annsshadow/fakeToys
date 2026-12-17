// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! FILE_FOLDER 的目录行 DTO（id/name/person/superior）。
//! 对应 lib.rs 中 complex_folder_id / complex_top / folder_list_top /
//! folder_list_id / folder_id / folder2_list_top 共 6 处同形状的手写映射。
//!
//! 收益类型为「同形状复用 ≥3」（本族 6 处）：6 处 SELECT 都恰好投影
//! `id, name, person, superior` 四列且全部被消费（无冗余列可收窄），但同一份
//! 键集、NULL 语义与「superior 为空时省略键」的规则被手抄六遍。
//!
//! NULL 语义与手写代码逐字段一致：
//! - `id`：裸 `row.get`（推断 String），NULL 会 panic；保持原样。
//! - `name` / `person`：`Option<String>` + `unwrap_or_default()`，NULL → `""`。
//! - `superior`：旧代码用 `row_opt_json::<String>`，NULL 时**不插入该键**
//!   （不是 null），故 DTO 用 `Option<String>` + `skip_serializing_if`。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct FolderRow {
    pub id: String,
    pub name: String,
    pub person: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub superior: Option<String>,
}

impl FolderRow {
    /// 从一行 4 列（id, name, person, superior）的 SELECT 结果构造 DTO。
    pub fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            name: row.get::<_, Option<String>>("name").unwrap_or_default(),
            person: row.get::<_, Option<String>>("person").unwrap_or_default(),
            superior: row.get::<_, Option<String>>("superior"),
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

    const DTO_SRC: &str = include_str!("folder_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    /// 6 处同形状映射。
    const FUNCS: [&str; 6] = [
        "complex_folder_id",
        "complex_top",
        "folder_list_top",
        "folder_list_id",
        "folder_id",
        "folder2_list_top",
    ];

    /// 目标投影：恰好 4 列（legacy 别名原文）。
    const ALIASES: [&str; 4] = ["id", "name", "person", "superior"];

    /// 契约一：serde 键 == SELECT 别名集合。
    ///
    /// 默认行（superior 为 NULL）只序列化 3 键，`superior` 整体缺席；
    /// 有上级目录时 4 键齐全。
    #[test]
    fn dto_contract_folder_row_fields_match_select() {
        let default_keys = serialized_keys(&FolderRow::default());
        assert_eq!(default_keys, ["id", "name", "person"]);
        let full_keys = serialized_keys(&FolderRow {
            superior: Some("s".to_string()),
            ..FolderRow::default()
        });
        assert_eq!(full_keys.len(), ALIASES.len());
        for name in FUNCS {
            let aliases = select_aliases(function_body(LIB_SRC, name), "SELECT ", " FROM ");
            assert_fields_match_aliases(&default_keys, &aliases, &["superior"]);
            assert_fields_match_aliases(&full_keys, &aliases, &[]);
        }
    }

    /// 契约二：投影已是最小集（4 列全部被消费，无冗余列）。
    #[test]
    fn dto_contract_folder_row_projection_is_minimal() {
        for name in FUNCS {
            let aliases = select_aliases(function_body(LIB_SRC, name), "SELECT ", " FROM ");
            let mut actual = aliases.clone();
            actual.sort();
            let mut expected: Vec<String> = ALIASES.iter().map(|s| s.to_string()).collect();
            expected.sort();
            assert_eq!(actual, expected, "{name}: 投影必须恰好是 4 列");
        }
    }

    /// 契约三：from_row 读的列 == DTO 字段。
    #[test]
    fn dto_contract_folder_row_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 FolderRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(cols, ["id", "name", "person", "superior"]);
    }

    /// 契约四：逐字段 NULL 语义。
    #[test]
    fn dto_contract_folder_row_null_semantics() {
        let v = serde_json::to_value(FolderRow::default()).expect("DTO 必须可序列化");
        assert_eq!(
            &v,
            &serde_json::json!({"id": "", "name": "", "person": ""}),
            "各字段 NULL 语义不符手写代码（superior 必须缺席）"
        );
        assert!(
            !v.as_object().expect("对象").contains_key("superior"),
            "superior 为 NULL 时不得输出 superior: null"
        );
        // 回归保护：id 必须保持裸 get（NULL panic），不得放宽为 Option。
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 FolderRow::from_row")..];
        assert!(
            from.contains("id: row.get(\"id\")"),
            "id 必须保持裸 get（NULL panic），不得放宽为 Option"
        );
    }

    /// 契约五：6 处 handler 全部走 DTO，且恰好各 1 次。
    #[test]
    fn dto_contract_folder_row_handlers_use_dto() {
        assert_eq!(
            LIB_SRC.matches("FolderRow::from_row(").count(),
            FUNCS.len(),
            "6 处同形映射必须全部走 FolderRow"
        );
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            assert_eq!(
                body.matches("FolderRow::from_row(").count(),
                1,
                "{name}: 目标 handler 必须恰好调用 1 次 FolderRow::from_row"
            );
            assert!(
                !body.contains("\"superior\".to_string()"),
                "{name}: 仍残留手写 superior 键"
            );
        }
    }
}
