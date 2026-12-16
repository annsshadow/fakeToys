// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! PP_C_TASK / x_task 待办列表行 DTO：filter 走 PP_C_TASK 23 列，paging 走 x_task 新栈 9 列，
//! manage 列表走三键简行（id/title/person）。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// `/task/list/my/filter/{page}/size/{size}` 的响应行（PP_C_TASK 23 列）。
///
/// 字段名保持 legacy 驼峰；可空字符串列按 legacy 语义用 `String`，NULL 输出 `""`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskListRow {
    pub id: String,
    pub job: String,
    pub title: String,
    pub start_time: String,
    pub work: String,
    pub application: String,
    pub application_name: String,
    pub application_alias: String,
    pub process: String,
    pub process_name: String,
    pub activity: String,
    pub activity_name: String,
    pub activity_type: String,
    pub activity_token: String,
    pub person: String,
    pub identity: String,
    pub unit: String,
    pub creator_person: String,
    pub creator_identity: String,
    pub creator_unit: String,
    pub expire_time: String,
    pub create_time: String,
    pub update_time: String,
}

impl TaskListRow {
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("xid").unwrap_or_default(),
            job: row.get::<_, Option<String>>("xjob").unwrap_or_default(),
            title: row.get::<_, Option<String>>("xtitle").unwrap_or_default(),
            start_time: row
                .get::<_, Option<String>>("xstartTime")
                .unwrap_or_default(),
            work: row.get::<_, Option<String>>("xwork").unwrap_or_default(),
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
            activity: row
                .get::<_, Option<String>>("xactivity")
                .unwrap_or_default(),
            activity_name: row
                .get::<_, Option<String>>("xactivityName")
                .unwrap_or_default(),
            activity_type: row
                .get::<_, Option<String>>("xactivityType")
                .unwrap_or_default(),
            activity_token: row
                .get::<_, Option<String>>("xactivityToken")
                .unwrap_or_default(),
            person: row.get::<_, Option<String>>("xperson").unwrap_or_default(),
            identity: row
                .get::<_, Option<String>>("xidentity")
                .unwrap_or_default(),
            unit: row.get::<_, Option<String>>("xunit").unwrap_or_default(),
            creator_person: row
                .get::<_, Option<String>>("xcreatorPerson")
                .unwrap_or_default(),
            creator_identity: row
                .get::<_, Option<String>>("xcreatorIdentity")
                .unwrap_or_default(),
            creator_unit: row
                .get::<_, Option<String>>("xcreatorUnit")
                .unwrap_or_default(),
            expire_time: row
                .get::<_, Option<String>>("xexpireTime")
                .unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("xcreateTime")
                .unwrap_or_default(),
            update_time: row
                .get::<_, Option<String>>("xupdateTime")
                .unwrap_or_default(),
        }
    }
}

/// `/task/list/my/paging/{page}/size/{size}` 的响应行（x_task 新栈 JOIN 9 列）。
///
/// `applicationName`/`activityName`/`dueTime` 优先取同名列，空串时回退到
/// `pp_*` 子查询列；`id` 是主键，legacy 直接 `row.get("id")` 读取。
/// 可空字符串列按 legacy 语义用 `String`，NULL 输出 `""`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskPagingRow {
    pub id: String,
    pub work: String,
    pub title: String,
    pub process_name: String,
    pub task_status: String,
    pub create_time: String,
    pub application_name: String,
    pub activity_name: String,
    pub due_time: String,
}

impl TaskPagingRow {
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            work: row.get::<_, Option<String>>("work").unwrap_or_default(),
            title: row.get::<_, Option<String>>("title").unwrap_or_default(),
            process_name: row.get::<_, Option<String>>("process").unwrap_or_default(),
            task_status: row
                .get::<_, Option<String>>("task_status")
                .unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("create_time")
                .unwrap_or_default(),
            application_name: row
                .get::<_, Option<String>>("applicationName")
                .filter(|v| !v.is_empty())
                .or_else(|| row.get::<_, Option<String>>("pp_application_name"))
                .unwrap_or_default(),
            activity_name: row
                .get::<_, Option<String>>("activityName")
                .filter(|v| !v.is_empty())
                .or_else(|| row.get::<_, Option<String>>("pp_activity_name"))
                .unwrap_or_default(),
            due_time: row
                .get::<_, Option<String>>("dueTime")
                .filter(|v| !v.is_empty())
                .or_else(|| row.get::<_, Option<String>>("pp_due_time"))
                .unwrap_or_default(),
        }
    }
}

/// `/task/list/date/.../manage` 与 `/task/list/person/.../manage` 的响应行。
///
/// 两处 legacy 映射都只序列化 `{id, title, person}` 三键，SELECT 却多取一列
/// `xcreateTime`（仅供 WHERE/ORDER BY，从不进响应）。字段名保持 legacy 驼峰，
/// 可空字符串按 legacy 语义用 `String`，NULL 输出 `""`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskBriefRow {
    pub id: String,
    pub title: String,
    pub person: String,
}

impl TaskBriefRow {
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("xid").unwrap_or_default(),
            title: row.get::<_, Option<String>>("xtitle").unwrap_or_default(),
            person: row.get::<_, Option<String>>("xperson").unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, assert_legacy_null_semantics, function_body, legacy_key,
        row_get_columns, select_aliases, serialized_keys,
    };

    use super::{TaskBriefRow, TaskListRow, TaskPagingRow};

    // 本 DTO 自身源码，用于核对 from_row 的列来源。
    const DTO_SRC: &str = include_str!("task.rs");

    #[test]
    fn dto_contract_task_list_row_fields_match_select() {
        let src = include_str!("../task.rs");
        let aliases = select_aliases(
            function_body(src, "task_list_my_filter_page_size_size_core"),
            "SELECT ",
            " FROM PP_C_TASK WHERE xperson = $3",
        );
        let fields = serialized_keys(&TaskListRow::default());
        assert_fields_match_aliases(&fields, &aliases, &[]);
    }

    #[test]
    fn dto_contract_task_paging_row_fields_match_select() {
        let src = include_str!("../task.rs");
        let aliases = select_aliases(
            function_body(src, "task_list_my_paging_page_size_size_core"),
            "SELECT ",
            " FROM x_task t WHERE t.deleted_at IS NULL",
        );
        // `t.process` 在 legacy 响应里叫 processName（与 PP_C_TASK 行同键），按 DTO 字段名对齐。
        let aliases: Vec<String> = aliases
            .into_iter()
            .map(|a| {
                if legacy_key(&a) == "process" {
                    "processName".to_string()
                } else {
                    a
                }
            })
            .collect();
        let fields = serialized_keys(&TaskPagingRow::default());
        assert_fields_match_aliases(
            &fields,
            &aliases,
            &["ppApplicationName", "ppActivityName", "ppDueTime"],
        );
    }

    #[test]
    fn dto_contract_task_rows_null_maps_to_empty_string() {
        // NULL 列 → ""（不是 null）：把任一字段改回 Option<String> 时本测试变红。
        assert_legacy_null_semantics::<TaskListRow>("TaskListRow");
        assert_legacy_null_semantics::<TaskPagingRow>("TaskPagingRow");
        assert_legacy_null_semantics::<TaskBriefRow>("TaskBriefRow");
    }

    // t22：两个 manage 列表此前 SELECT 4 列却只序列化 3 键。投影收窄后，serde
    // 键必须与 SELECT 别名一一对应（逐函数核对，漏收窄/别名漂移即变红）。
    #[test]
    fn dto_contract_task_brief_row_fields_match_select() {
        let src = include_str!("../task.rs");
        let keys = serialized_keys(&TaskBriefRow::default());
        for handler in [
            "task_list_date_hour_exclude_draft_manage",
            "task_list_person_exclude_draft_manage",
        ] {
            let aliases = select_aliases(function_body(src, handler), "SELECT ", " FROM PP_C_TASK");
            assert_fields_match_aliases(&keys, &aliases, &[]);
        }
    }

    /// from_row 只能读这三个真实列，漏列会运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_task_brief_row_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("impl TaskBriefRow")
            .expect("找不到 TaskBriefRow impl")..];
        let mut cols = row_get_columns(from);
        cols.sort();
        cols.dedup();
        assert_eq!(
            cols,
            ["xid", "xperson", "xtitle"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }
}
