// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 推送模板行 DTO：`{id, name, title, content}` 四键。
//!
//! `template_list` / `template_get` 两处用完全相同的手写 `Map::from_iter` 映射这
//! 四键；SELECT 恰好取 `id, name, title, content` 四列，投影已是最小集。统一到本
//! DTO 后仅消除手写映射，键名与 NULL 语义仍与 legacy 逐列一致。
//!
//! NULL 语义严格复刻 legacy：四列全部用裸 `row.get`（NULL → panic），不改成
//! `Option<String>` + `unwrap_or_default`。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 推送模板行。字段名保持 legacy 驼峰。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateRow {
    pub id: String,
    pub name: String,
    pub title: String,
    pub content: String,
}

impl TemplateRow {
    /// 从一行四列（id, name, title, content）构造 DTO。
    /// 逐列复刻 legacy 的 NULL 语义：四列全部裸 get（NULL → panic）。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            name: row.get("name"),
            title: row.get("title"),
            content: row.get("content"),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, function_body, row_get_columns, select_aliases_all,
        serialized_keys,
    };

    use super::TemplateRow;

    const DTO_SRC: &str = include_str!("template.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    fn from_row_src() -> &'static str {
        let tail = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 TemplateRow::from_row")..];
        &tail[..tail.find("#[cfg(test)]").expect("找不到测试模块边界")]
    }

    #[test]
    fn dto_contract_template_row_fields_match_select() {
        let keys = serialized_keys(&TemplateRow::default());
        assert_eq!(
            keys,
            ["content", "id", "name", "title"],
            "DTO 序列化键必须与 legacy JSON 键一致"
        );
        for name in ["template_list", "template_get"] {
            let body = function_body(LIB_SRC, name);
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            let main = sets
                .iter()
                .find(|aliases| aliases.iter().any(|a| a == "content"))
                .unwrap_or_else(|| panic!("{name}: 找不到含 content 的四列主投影"));
            assert_fields_match_aliases(&keys, main, &[]);
        }
    }

    #[test]
    fn dto_contract_template_row_from_row_columns_match_fields() {
        let cols = row_get_columns(from_row_src());
        assert_eq!(
            cols,
            ["content", "id", "name", "title"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    #[test]
    fn dto_contract_template_row_null_semantics_per_field() {
        let flat: String = from_row_src()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        for col in ["id", "name", "title", "content"] {
            let bare = format!("row.get(\"{col}\")");
            assert!(flat.contains(&bare), "{col} 必须保持裸 get（NULL → panic）");
            assert!(
                !flat.contains(&format!("Option<String>>(\"{col}\")")),
                "{col} 不得改成 Option（会改变 NULL 语义）"
            );
        }
    }
}
