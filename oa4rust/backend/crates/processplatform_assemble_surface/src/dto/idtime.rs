// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 三键行 DTO：`{id, createTime, updateTime}` 是 surface 里最常见的行形状，
//! 此前散落在各模块手写的 Map 里，字段名与列名靠人肉对齐。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 只带主键与时间戳的行。
///
/// 字段名保持 legacy 驼峰；可空字符串列用 `String`，NULL 输出 `""`
/// （与 legacy `unwrap_or_default` 一致）。旧手写映射里若某列用非 `Option`
/// 的 `row.get`，NULL 会在运行时 panic；统一到本 DTO 后一律是空串。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdTimeRow {
    pub id: String,
    pub create_time: String,
    pub update_time: String,
}

impl IdTimeRow {
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("xid").unwrap_or_default(),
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

    use super::IdTimeRow;

    // 第一个使用者：文件列表。它原来选 6 列却只序列化 3 键，多出的三列从未
    // 出现在响应里；投影收敛后必须与 DTO 严格一一对应。
    #[test]
    fn dto_contract_id_time_row_fields_match_select() {
        let src = include_str!("../file.rs");
        let aliases = select_aliases(
            function_body(src, "file_list_application_applicationFlag"),
            "SELECT ",
            " FROM PP_E_FILE WHERE xapplication = $1",
        );
        assert_fields_match_aliases(&serialized_keys(&IdTimeRow::default()), &aliases, &[]);
    }

    #[test]
    fn dto_contract_id_time_row_null_maps_to_empty_string() {
        assert_legacy_null_semantics::<IdTimeRow>("IdTimeRow");
    }

    // 单行端点（内容 / 下载）与列表共用同一行形状：投影也必须一致。
    #[test]
    fn dto_contract_id_time_row_single_row_endpoints_match_select() {
        let src = include_str!("../file.rs");
        for handler in [
            "file_flag_application_applicationFlag_content",
            "file_flag_application_applicationFlag_download",
        ] {
            let aliases = select_aliases(
                function_body(src, handler),
                "SELECT ",
                " FROM PP_E_FILE WHERE xid = $1",
            );
            assert_fields_match_aliases(&serialized_keys(&IdTimeRow::default()), &aliases, &[]);
        }
    }

    #[test]
    fn dto_contract_id_time_row_other_modules_match_select() {
        let control = include_str!("../control.rs");
        let aliases = select_aliases(
            function_body(control, "control_workorworkcompleted_workOrWorkCompleted"),
            "SELECT ",
            " FROM PP_C_KEYLOCK WHERE xwork = $1",
        );
        assert_fields_match_aliases(&serialized_keys(&IdTimeRow::default()), &aliases, &[]);

        let keylock = include_str!("../keylock.rs");
        for handler in ["keylock_lock", "keylock_lock_mockputtopost"] {
            let aliases = select_aliases(
                function_body(keylock, handler),
                "SELECT ",
                " FROM PP_C_KEYLOCK WHERE xid = $1",
            );
            assert_fields_match_aliases(&serialized_keys(&IdTimeRow::default()), &aliases, &[]);
        }

        let datarecord = include_str!("../datarecord.rs");
        let get = select_aliases(
            function_body(datarecord, "datarecord_get_job_job_path_path"),
            "SELECT ",
            " FROM PP_C_DATA_RECORD WHERE xid = $1",
        );
        assert_fields_match_aliases(&serialized_keys(&IdTimeRow::default()), &get, &[]);
        let list = select_aliases(
            function_body(datarecord, "datarecord_list_job_job"),
            "SELECT ",
            " FROM PP_C_DATA_RECORD WHERE xjob = $1",
        );
        assert_fields_match_aliases(&serialized_keys(&IdTimeRow::default()), &list, &[]);
    }
}
