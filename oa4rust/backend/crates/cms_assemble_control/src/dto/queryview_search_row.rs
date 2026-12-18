// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `queryview_search` 三个同形搜索行（设计/视图/流程）的 DTO。
//!
//! 三处手写 `Map::from_iter` 的键集与顺序完全一致（id/name/category），
//! 其中视图族的 `category` 来自 `x_query_view.query_type`（SQL 里已
//! `query_type AS category` 别名，前端契约不变）。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct QueryviewSearchRow {
    pub id: String,
    pub name: String,
    pub category: String,
}

impl QueryviewSearchRow {
    /// 对应 `SELECT id, name, category FROM ...`（设计/流程/视图三族）。
    /// `id` 是主键，裸 `get::<String>`（NULL 会 panic，与手写代码一致）；
    /// `name`/`category` 为 NULL → ""。
    pub fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, String>("id"),
            name: row.get::<_, Option<String>>("name").unwrap_or_default(),
            category: row.get::<_, Option<String>>("category").unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        function_body, legacy_key, row_get_columns, select_aliases_all, serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("queryview_search_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const ALIASES: [&str; 3] = ["category", "id", "name"];

    /// 四个同形 SELECT 投影都必须归一化为 {id,name,category}，且恰好四处
    /// （设计/视图/流程 + 组织域；组织域的 unitName 是计算字段，仍由 handler 追加）。
    #[test]
    fn dto_contract_queryview_search_rows_match_selects() {
        let body = function_body(LIB_SRC, "queryview_search");
        let sets = select_aliases_all(body, "SELECT ", " FROM ");
        let mut matching = 0;
        for aliases in &sets {
            let mut normalized: Vec<String> = aliases.iter().map(|a| legacy_key(a)).collect();
            normalized.sort();
            normalized.dedup();
            if normalized == ALIASES {
                matching += 1;
            }
        }
        assert_eq!(
            matching, 4,
            "设计/视图/流程/组织四族同形投影必须恰好 4 处，实际 SELECT 集合 = {sets:?}"
        );
        let keys = serialized_keys(&QueryviewSearchRow::default());
        assert_eq!(keys, ALIASES, "DTO 键集必须与 legacy 一致");
    }

    /// from_row 只读 id/name/category 三列。
    #[test]
    fn dto_contract_queryview_search_from_row_columns() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src.find("fn from_row").expect("找不到 from_row")..];
        assert_eq!(row_get_columns(from), ALIASES, "from_row 列必须与根集一致");
    }

    /// NULL 语义：id 裸 get（NULL panic），name/category NULL → ""。
    #[test]
    fn dto_contract_queryview_search_null_semantics() {
        let v = serde_json::to_value(QueryviewSearchRow::default()).expect("DTO 必须可序列化");
        assert_eq!(v, serde_json::json!({"id": "", "name": "", "category": ""}));
        let from = &DTO_SRC[DTO_SRC.find("fn from_row").expect("找不到 from_row")..];
        assert!(
            from.contains("id: row.get::<_, String>(\"id\")"),
            "id 必须保持裸 get（NULL panic），不得放宽为 Option"
        );
    }

    /// 四个循环都必须经由 DTO 输出基础三键（不得残留手写映射）。
    #[test]
    fn dto_contract_queryview_search_handlers_use_dto() {
        let body = function_body(LIB_SRC, "queryview_search");
        assert_eq!(
            body.matches("QueryviewSearchRow::from_row(").count(),
            4,
            "设计/视图/流程/组织四族必须各调用一次 QueryviewSearchRow::from_row"
        );
    }
}
