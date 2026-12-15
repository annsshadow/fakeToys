// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! PP_C_READ / 已阅列表行 DTO：read 与 readcompleted 两个族共用同一 SELECT 形状（17 列）。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// `/read/list/my/*` 与 `/readcompleted/list/my/*` 的响应行。
///
/// 字段名保持 legacy 驼峰；列全部来自 SELECT 表达式（多为 COALESCE/常量），
/// 沿用 legacy 语义：可空字符串列用 `String`，NULL 输出 `""`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadListRow {
    pub id: String,
    pub job: String,
    pub work: String,
    pub work_completed: String,
    pub read: String,
    pub title: String,
    pub application: String,
    pub application_name: String,
    pub application_alias: String,
    pub process: String,
    pub process_name: String,
    pub serial: String,
    pub person: String,
    pub identity: String,
    pub unit: String,
    pub create_time: String,
    pub update_time: String,
}

impl ReadListRow {
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("xid").unwrap_or_default(),
            job: row.get::<_, Option<String>>("xjob").unwrap_or_default(),
            work: row.get::<_, Option<String>>("xwork").unwrap_or_default(),
            work_completed: row
                .get::<_, Option<String>>("xworkCompleted")
                .unwrap_or_default(),
            read: row.get::<_, Option<String>>("xread").unwrap_or_default(),
            title: row.get::<_, Option<String>>("xtitle").unwrap_or_default(),
            application: row
                .get::<_, Option<String>>("xapplication")
                .unwrap_or_default(),
            application_name: row
                .get::<_, Option<String>>("xapplicationName")
                .unwrap_or_default(),
            application_alias: row
                .get::<_, Option<String>>("xapplicationAlias")
                .unwrap_or_default(),
            process: row.get::<_, Option<String>>("xprocess").unwrap_or_default(),
            process_name: row
                .get::<_, Option<String>>("xprocessName")
                .unwrap_or_default(),
            serial: row.get::<_, Option<String>>("xserial").unwrap_or_default(),
            person: row.get::<_, Option<String>>("xperson").unwrap_or_default(),
            identity: row
                .get::<_, Option<String>>("xidentity")
                .unwrap_or_default(),
            unit: row.get::<_, Option<String>>("xunit").unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("xcreateTime")
                .unwrap_or_default(),
            update_time: row
                .get::<_, Option<String>>("xupdateTime")
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, assert_legacy_null_semantics, function_body, select_aliases,
        serialized_keys,
    };

    use super::ReadListRow;

    #[test]
    fn dto_contract_read_list_row_fields_match_select() {
        let read_src = include_str!("../read.rs");
        let read = select_aliases(
            function_body(read_src, "read_list_my_paging_page_size_size_core"),
            "SELECT ",
            " FROM x_read r LEFT JOIN x_work w ON w.id = r.work_id WHERE r.person = $3",
        );
        let readcompleted_src = include_str!("../readcompleted.rs");
        let readcompleted = select_aliases(
            function_body(
                readcompleted_src,
                "readcompleted_list_my_paging_page_size_size_core",
            ),
            "SELECT ",
            " FROM x_readcompleted rc LEFT JOIN x_work w ON w.id = rc.work_id WHERE rc.person = $3",
        );

        // 两个族共用同一个 DTO：投影必须一致。
        assert_eq!(
            read, readcompleted,
            "read 与 readcompleted 的 SELECT 投影已分叉"
        );

        let fields = serialized_keys(&ReadListRow::default());
        assert_fields_match_aliases(&fields, &read, &[]);
    }

    #[test]
    fn dto_contract_read_list_row_null_maps_to_empty_string() {
        // NULL 列 → ""（不是 null）：把任一字段改回 Option<String> 时本测试变红。
        assert_legacy_null_semantics::<ReadListRow>("ReadListRow");
    }

    #[test]
    fn dto_contract_read_id_row_fields_match_select() {
        let src = include_str!("../read.rs");
        let aliases = select_aliases(
            function_body(src, "read_id"),
            "SELECT ",
            " FROM PP_C_READ WHERE xid = $1",
        );
        let fields = serialized_keys(&ReadListRow::default());
        assert_fields_match_aliases(&fields, &aliases, &[]);
    }
}
