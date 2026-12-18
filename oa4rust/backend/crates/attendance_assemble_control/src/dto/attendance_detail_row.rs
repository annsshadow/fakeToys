// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 考勤明细行的 4 键 DTO（id/personId/date/status）。
//! 对应 lib.rs 中 attendancedetail_* 共 12 处同形状的手写 Map::from_iter 映射
//! （含 mobilepreview 的空态分支，用同一 DTO 构造以保证 JSON 形状一致）。
//! 列名 snake_case 与 SELECT 别名一致；serde rename 输出 camelCase JSON 键 personId。
//! NULL 语义严格复刻旧代码：4 字段均为 NULL→""。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct AttendanceDetailRow {
    pub id: String,
    #[serde(rename = "personId")]
    pub person_id: String,
    pub date: String,
    pub status: String,
}

impl AttendanceDetailRow {
    /// 从一行 4 列（id, person_id, date, status）的 SELECT 结果构造 DTO。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            person_id: row
                .get::<_, Option<String>>("person_id")
                .unwrap_or_default(),
            date: row.get::<_, Option<String>>("date").unwrap_or_default(),
            status: row.get::<_, Option<String>>("status").unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, assert_legacy_null_semantics, function_body, row_get_columns,
        select_aliases_all, serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("attendance_detail_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 12] = [
        "attendancedetail_filter_list",
        "attendancedetail_filter_list_topUnit",
        "attendancedetail_filter_list_user",
        "attendancedetail_filter_list_id_next_count",
        "attendancedetail_filter_list_id_prev_count",
        "attendancedetail_list_persons_nonesign",
        "attendancedetail_list_file_id",
        "attendancedetail_mobile_filter_list_page_page_count_count",
        "attendancedetail_mobile_mobilepreview",
        "attendancedetail_mobile_my",
        "attendancedetail_mobile_id",
        "attendancedetail_id",
    ];

    /// 契约一：serde 键（camelCase）必须与每个目标函数的数据 SELECT 别名一一对应。
    #[test]
    fn dto_contract_attendance_detail_fields_match_select() {
        let keys = serialized_keys(&AttendanceDetailRow::default());
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            let data_proj = sets
                .iter()
                .find(|aliases| aliases.len() == 4)
                .unwrap_or_else(|| panic!("{name}: 找不到 4 列数据投影，实际 {sets:?}"));
            assert_fields_match_aliases(&keys, data_proj, &[]);
        }
    }

    /// 契约二：from_row 只能读这 4 个真实列，漏列会运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_attendance_detail_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 AttendanceDetailRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["date", "id", "person_id", "status"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 契约三：逐字段 NULL 语义（4 字段 NULL→""）。
    #[test]
    fn dto_contract_attendance_detail_null_semantics() {
        assert_legacy_null_semantics::<AttendanceDetailRow>("AttendanceDetailRow");
        let v = serde_json::to_value(AttendanceDetailRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 4, "DTO 必须恰好 4 键");
        assert_eq!(
            &v,
            &serde_json::json!({
                "id": "", "personId": "", "date": "", "status": "",
            }),
            "各字段 NULL 语义不符手写代码"
        );
    }
}
