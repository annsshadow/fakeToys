// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 考勤管理员行的 5 键 DTO（id/personId/unitId/creator/createTime）。
//! 对应 lib.rs 中 attendanceadmin_list_all 与 attendanceadmin_id（后者含
//! hardcoded 空态分支，用同一 DTO struct literal 保证 JSON 形状一致）。
//! 列名 snake_case 与 SELECT 别名一致；serde rename 输出 camelCase JSON 键。
//! NULL 语义严格复刻旧代码：5 字段均为 NULL→""。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct AttendanceAdminRow {
    pub id: String,
    #[serde(rename = "personId")]
    pub person_id: String,
    #[serde(rename = "unitId")]
    pub unit_id: String,
    pub creator: String,
    #[serde(rename = "createTime")]
    pub create_time: String,
}

impl AttendanceAdminRow {
    /// 从一行 5 列（id, person_id, unit_id, creator, create_time）的 SELECT 结果构造 DTO。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            person_id: row
                .get::<_, Option<String>>("person_id")
                .unwrap_or_default(),
            unit_id: row.get::<_, Option<String>>("unit_id").unwrap_or_default(),
            creator: row.get::<_, Option<String>>("creator").unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("create_time")
                .unwrap_or_default(),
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

    const DTO_SRC: &str = include_str!("attendance_admin_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 2] = ["attendanceadmin_list_all", "attendanceadmin_id"];

    /// 契约一：serde 键（camelCase）必须与每个目标函数的数据 SELECT 别名一一对应。
    #[test]
    fn dto_contract_admin_fields_match_select() {
        let keys = serialized_keys(&AttendanceAdminRow::default());
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            let data_proj = sets
                .iter()
                .find(|aliases| aliases.len() == 5)
                .unwrap_or_else(|| panic!("{name}: 找不到 5 列数据投影，实际 {sets:?}"));
            assert_fields_match_aliases(&keys, data_proj, &[]);
        }
    }

    /// 契约二：from_row 只能读这 5 个真实列。
    #[test]
    fn dto_contract_admin_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 AttendanceAdminRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["create_time", "creator", "id", "person_id", "unit_id"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 契约三：逐字段 NULL 语义（5 字段 NULL→""）。
    #[test]
    fn dto_contract_admin_null_semantics() {
        assert_legacy_null_semantics::<AttendanceAdminRow>("AttendanceAdminRow");
        let v = serde_json::to_value(AttendanceAdminRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 5, "DTO 必须恰好 5 键");
        assert_eq!(
            &v,
            &serde_json::json!({
                "id": "", "personId": "", "unitId": "", "creator": "", "createTime": "",
            }),
            "各字段 NULL 语义不符手写代码"
        );
    }
}
