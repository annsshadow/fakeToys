// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 流程设计器列表 / 详情行 DTO：`designer_list_flows` 与 `designer_get_flow`
//! 原来用手写 `Map::from_iter` / `map.insert` 拼响应，键名与列名靠人肉对齐。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;
use serde_json::Value;

/// `/processplatform/assemble/designer/list/{category}` 的响应行。
///
/// `version` 保持 legacy 的数字类型（不是字符串）；其余文本列 NULL → `""`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowListRow {
    pub id: String,
    pub name: String,
    pub category: String,
    pub status: String,
    pub version: i32,
    pub creator: String,
    pub create_time: String,
}

impl FlowListRow {
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            name: row.get::<_, Option<String>>("name").unwrap_or_default(),
            category: row.get::<_, Option<String>>("category").unwrap_or_default(),
            status: row.get::<_, Option<String>>("status").unwrap_or_default(),
            version: row.get::<_, Option<i32>>("version").unwrap_or(0),
            creator: row.get::<_, Option<String>>("creator").unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("create_time")
                .unwrap_or_default(),
        }
    }
}

/// `/processplatform/assemble/designer/get/{id}` 的响应。
///
/// `processDefinition` 只在 `process_definition` 能解析成 JSON 时出现
/// （legacy 行为：坏数据整键省略，不是 null）。
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowDetail {
    pub id: String,
    pub name: String,
    pub category: String,
    pub version: i32,
    pub creator: String,
    pub create_time: String,
    pub update_time: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process_definition: Option<Value>,
}

impl FlowDetail {
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            name: row.get::<_, Option<String>>("name").unwrap_or_default(),
            category: row.get::<_, Option<String>>("category").unwrap_or_default(),
            version: row.get::<_, Option<i32>>("version").unwrap_or(0),
            creator: row.get::<_, Option<String>>("creator").unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("create_time")
                .unwrap_or_default(),
            update_time: row
                .get::<_, Option<String>>("update_time")
                .unwrap_or_default(),
            process_definition: row
                .get::<_, Option<String>>("process_definition")
                .and_then(|s| serde_json::from_str::<Value>(&s).ok()),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use super::{FlowDetail, FlowListRow};
    use crate::dto::contract::{
        assert_fields_match_aliases, function_body, select_aliases, serialized_keys,
    };

    #[test]
    fn dto_contract_flow_list_row_matches_projection() {
        let src = include_str!("../designer_u2.rs");
        let aliases = select_aliases(
            function_body(src, "designer_list_flows"),
            // 函数里先有一条 COUNT 查询，用 `.query(`（不是 query_one）锚定行查询。
            ".query(\n            \"SELECT ",
            " FROM x_process_definition",
        );
        assert_fields_match_aliases(&serialized_keys(&FlowListRow::default()), &aliases, &[]);
    }

    #[test]
    fn dto_contract_flow_detail_matches_projection() {
        let src = include_str!("../designer_u2.rs");
        // process_definition 是入参：序列化成 processDefinition 前要先解析 JSON。
        let aliases = select_aliases(
            function_body(src, "designer_get_flow"),
            ".query_opt(\n            \"SELECT ",
            " FROM x_process_definition",
        );
        assert_fields_match_aliases(
            &serialized_keys(&FlowDetail::default()),
            &aliases,
            &["processDefinition"],
        );
    }
}
