// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 按日统计行的 3 键 DTO（id/workDate/status）。
//! 对应 lib.rs 中 statisticshow_*Day_* 共 5 处手写 Map::from_iter 映射；
//! 旧 SELECT 多取 unit_id（WIDE），收敛时投影收窄为 id/work_date/status 三列。
//! NULL 语义严格复刻旧代码：3 字段均为 NULL→""。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct StatisticDayRow {
    pub id: String,
    #[serde(rename = "workDate")]
    pub work_date: String,
    pub status: String,
}

impl StatisticDayRow {
    /// 从一行 3 列（id, work_date, status）的 SELECT 结果构造 DTO。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            work_date: row
                .get::<_, Option<String>>("work_date")
                .unwrap_or_default(),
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

    const DTO_SRC: &str = include_str!("statistic_day_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 5] = [
        "statisticshow_filter_topUnitDay_list_id_next_count",
        "statisticshow_filter_topUnitDay_list_id_prev_count",
        "statisticshow_topUnit_day_name_year_month",
        "statisticshow_unit_day_topUnit_name_date",
        "statisticshow_unit_day_name_year_month",
    ];

    /// 契约一：serde 键（camelCase）必须与每个目标函数的数据 SELECT 别名一一对应。
    #[test]
    fn dto_contract_statistic_day_fields_match_select() {
        let keys = serialized_keys(&StatisticDayRow::default());
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            let data_proj = sets
                .iter()
                .find(|aliases| aliases.len() == 3)
                .unwrap_or_else(|| panic!("{name}: 找不到 3 列数据投影，实际 {sets:?}"));
            assert_fields_match_aliases(&keys, data_proj, &[]);
        }
    }

    /// 契约二：from_row 只能读这 3 个真实列。
    #[test]
    fn dto_contract_statistic_day_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 StatisticDayRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["id", "status", "work_date"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 契约三：逐字段 NULL 语义（3 字段 NULL→""）。
    #[test]
    fn dto_contract_statistic_day_null_semantics() {
        assert_legacy_null_semantics::<StatisticDayRow>("StatisticDayRow");
        let v = serde_json::to_value(StatisticDayRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 3, "DTO 必须恰好 3 键");
        assert_eq!(
            &v,
            &serde_json::json!({
                "id": "", "workDate": "", "status": "",
            }),
            "各字段 NULL 语义不符手写代码"
        );
    }
}
