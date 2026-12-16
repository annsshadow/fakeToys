// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 记录行 DTO：`{id, title, createTime, updateTime}` 四键。
//!
//! 此前 `record_list_workorworkcompleted_*` 两个端点手写 `Map::from_iter`，
//! SELECT 投影了五列（`xjob` 从未进入响应）。统一到本 DTO 后投影收窄到实际
//! 序列化的四列，键名与可空语义仍与 legacy 完全一致（NULL → `""`）。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 记录列表行。字段名保持 legacy 驼峰；可空文本列用 `String`，NULL 输出 `""`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordRow {
    pub id: String,
    pub title: String,
    pub create_time: String,
    pub update_time: String,
}

impl RecordRow {
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("xid").unwrap_or_default(),
            title: row.get::<_, Option<String>>("xtitle").unwrap_or_default(),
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
        assert_fields_match_aliases, assert_legacy_null_semantics, function_body, row_get_columns,
        select_aliases, serialized_keys,
    };

    use super::RecordRow;

    // 本文件自身源码，用于核对 from_row 的列来源。
    const DTO_SRC: &str = include_str!("record.rs");
    const RECORD_SRC: &str = include_str!("../record.rs");
    const HANDLER: &str = "record_list_workorworkcompleted_workOrWorkCompleted";
    const CORE: &str =
        "record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core";

    /// serde 键必须与收窄后的 SELECT 别名一一对应（两个端点逐函数断言）。
    #[test]
    fn dto_contract_record_row_fields_match_select() {
        let keys = serialized_keys(&RecordRow::default());
        for name in [HANDLER, CORE] {
            let aliases =
                select_aliases(function_body(RECORD_SRC, name), "SELECT ", " FROM (SELECT");
            assert_fields_match_aliases(&keys, &aliases, &[]);
        }
    }

    /// from_row 只能读这四个真实列，漏列会在运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_record_row_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 RecordRow::from_row")..];
        let mut cols = row_get_columns(from);
        cols.sort();
        cols.dedup();
        assert_eq!(
            cols,
            ["xcreateTime", "xid", "xtitle", "xupdateTime"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// legacy 对所有列用 `unwrap_or_default`：NULL 序列化为空串而非 null。
    #[test]
    fn dto_contract_record_row_null_maps_to_empty_string() {
        assert_legacy_null_semantics::<RecordRow>("RecordRow");
    }
}
