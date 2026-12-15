// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! PP_C_TASKCOMPLETED 已办列表行 DTO（paging/filter 两个 core 共用同一 SELECT 形状）。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// `/taskcompleted/list/my/{paging,filter}/{page}/size/{size}` 的响应行。
///
/// 字段名保持 legacy 驼峰；取值沿用 legacy 语义：可空列按 `Option<String>` 读、
/// NULL 取默认值（空串），因此对外 JSON 与拆分前完全一致。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskCompletedListRow {
    pub id: String,
    pub job: String,
    pub title: String,
    pub start_time: String,
    pub completed_time: String,
    pub creator_person: String,
    pub creator_identity: String,
    pub creator_unit: String,
    pub application: String,
    pub application_name: String,
    pub application_alias: String,
    pub process: String,
    pub process_name: String,
    pub serial: String,
    pub person: String,
    pub activity_unique: String,
    pub create_time: String,
    pub update_time: String,
    pub task_status: String,
    pub job_id: String,
}

impl TaskCompletedListRow {
    /// 与 SELECT 列一一对应的按名取值；列缺失或为 NULL 时为空串，
    /// 与 legacy `u2_taskcompleted_list_row` 的 `unwrap_or_default()` 一致。
    pub(crate) fn from_row(row: &Row) -> Self {
        fn text(row: &Row, col: &str) -> String {
            row.get::<_, Option<String>>(col).unwrap_or_default()
        }

        Self {
            id: text(row, "xid"),
            job: text(row, "xjob"),
            title: text(row, "xtitle"),
            start_time: text(row, "xstartTime"),
            completed_time: text(row, "xcompletedTime"),
            creator_person: text(row, "xcreatorPerson"),
            creator_identity: text(row, "xcreatorIdentity"),
            creator_unit: text(row, "xcreatorUnit"),
            application: text(row, "xapplication"),
            application_name: text(row, "xapplicationName"),
            application_alias: text(row, "xapplicationAlias"),
            process: text(row, "xprocess"),
            process_name: text(row, "xprocessName"),
            serial: text(row, "xserial"),
            person: text(row, "xperson"),
            activity_unique: text(row, "xactivityUnique"),
            create_time: text(row, "xcreateTime"),
            update_time: text(row, "xupdateTime"),
            task_status: text(row, "task_status"),
            job_id: text(row, "job_id"),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, function_body, select_aliases, serialized_keys,
    };

    use super::TaskCompletedListRow;

    const FROM_ANCHOR: &str = " FROM PP_C_TASKCOMPLETED WHERE xperson = $3";

    #[test]
    fn dto_contract_taskcompleted_list_row_fields_match_select() {
        let src = include_str!("../taskcompleted.rs");

        // filter 与 paging 两个 core 的 SELECT 必须完全一致（否则同一个 DTO 无法同时服务）。
        let filter = select_aliases(
            function_body(src, "taskcompleted_list_my_filter_page_size_size_core"),
            "SELECT ",
            FROM_ANCHOR,
        );
        let paging = select_aliases(
            function_body(src, "taskcompleted_list_my_paging_page_size_size_core"),
            "SELECT ",
            FROM_ANCHOR,
        );
        assert_eq!(filter, paging, "filter 与 paging 的 SELECT 投影已分叉");

        let fields = serialized_keys(&TaskCompletedListRow::default());
        assert_fields_match_aliases(&fields, &filter, &[]);
    }
}
