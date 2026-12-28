// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 审批流转记录（工作日志）行 DTO：`/worklog/list/workorworkcompleted/{id}`
//! 的外层 SELECT 形状（14 列）。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 工作日志列表的响应行。
///
/// 字段名保持 legacy 驼峰；全部来自外层 SELECT 的别名表达式（内层多为
/// COALESCE/常量），沿用 legacy 语义：可空字符串列用 `String`，NULL 输出 `""`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorklogListRow {
    pub id: String,
    pub job: String,
    pub work: String,
    pub work_completed: String,
    pub title: String,
    pub person: String,
    pub identity: String,
    pub activity: String,
    pub activity_name: String,
    pub activity_type: String,
    pub create_time: String,
    pub update_time: String,
    pub content: String,
    pub action: String,
}

impl WorklogListRow {
    pub(crate) fn from_row(row: &Row) -> Self {
        let mut content = row.get::<_, Option<String>>("xcontent").unwrap_or_default();
        if row.get::<_, Option<String>>("xactivityType").as_deref() == Some("return") {
            if let Ok(event) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(reason) = event.get("reason").and_then(|value| value.as_str()) {
                    content = reason.to_owned();
                }
            }
        }
        Self {
            id: row.get::<_, Option<String>>("xid").unwrap_or_default(),
            job: row.get::<_, Option<String>>("xjob").unwrap_or_default(),
            work: row.get::<_, Option<String>>("xwork").unwrap_or_default(),
            work_completed: row
                .get::<_, Option<String>>("xworkCompleted")
                .unwrap_or_default(),
            title: row.get::<_, Option<String>>("xtitle").unwrap_or_default(),
            person: row.get::<_, Option<String>>("xperson").unwrap_or_default(),
            identity: row
                .get::<_, Option<String>>("xidentity")
                .unwrap_or_default(),
            activity: row
                .get::<_, Option<String>>("xactivity")
                .unwrap_or_default(),
            activity_name: row
                .get::<_, Option<String>>("xactivityName")
                .unwrap_or_default(),
            activity_type: row
                .get::<_, Option<String>>("xactivityType")
                .unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("xcreateTime")
                .unwrap_or_default(),
            update_time: row
                .get::<_, Option<String>>("xupdateTime")
                .unwrap_or_default(),
            // t149：审批意见原文（x_record.content）与动作中文语义（按 record_type 映射，SQL 侧已映射）。
            content,
            action: row.get::<_, Option<String>>("xaction").unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, assert_legacy_null_semantics, function_body, select_aliases,
        serialized_keys,
    };

    use super::WorklogListRow;

    /// 外层 SELECT 投影（内层子查询之前的部分）。
    fn outer_aliases() -> Vec<String> {
        let src = include_str!("../worklog.rs");
        select_aliases(
            function_body(src, "worklog_list_workorworkcompleted_workOrWorkCompleted"),
            "SELECT ",
            " FROM (SELECT r.id AS xid",
        )
    }

    #[test]
    fn dto_contract_worklog_list_row_fields_match_select() {
        let aliases = outer_aliases();
        assert_eq!(
            aliases.len(),
            14,
            "外层 SELECT 应恰好投影 14 列：{aliases:?}"
        );
        let fields = serialized_keys(&WorklogListRow::default());
        assert_fields_match_aliases(&fields, &aliases, &[]);
    }

    #[test]
    fn dto_contract_worklog_list_row_has_no_fabricated_fields() {
        // x_record 没有 status/source/text/opinion 这些列；旧映射也不得伪造。
        let fields = serialized_keys(&WorklogListRow::default());
        for bogus in ["status", "source", "text", "opinion"] {
            assert!(
                !fields.iter().any(|f| f == bogus),
                "SELECT 无 {bogus} 真列，禁止伪造"
            );
        }
    }

    #[test]
    fn dto_contract_worklog_list_row_null_maps_to_empty_string() {
        // NULL 列 → ""（不是 null）：把任一字段改回 Option<String> 时本测试变红。
        assert_legacy_null_semantics::<WorklogListRow>("WorklogListRow");
    }
}
