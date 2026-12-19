// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_attendance_statisticshow 的 4 键 topUnit 统计行 DTO（id/year/month/status）。
//! 对应 lib.rs 中 statisticshow_filter_topUnitMonth_list_id_next_count /
//! statisticshow_filter_topUnitMonth_list_id_prev_count /
//! statisticshow_topUnit_name_year_month 共 3 处逐字相同的 Map::from_iter 手写映射。
//!
//! 收益类型为「同形状复用 ≥3」：三处 SELECT 都投影
//! `id, unit_id, year, month, status`，其中 `unit_id` 只用于 WHERE
//!（`unit_id IS NULL`）不被映射消费，按口径保留；其余 4 列与 DTO 一一对应。
//!
//! NULL 语义与手写代码逐字段一致：4 字段均为
//! `row.get::<_, Option<String>>(..).unwrap_or_default()`，即 NULL → `""`。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub(crate) struct StatisticShowTopUnitRow {
    pub id: String,
    pub year: String,
    pub month: String,
    pub status: String,
}

impl StatisticShowTopUnitRow {
    /// 从一行（id, year, month, status）构造；`unit_id` 不在 DTO 里。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            year: row.get::<_, Option<String>>("year").unwrap_or_default(),
            month: row.get::<_, Option<String>>("month").unwrap_or_default(),
            status: row.get::<_, Option<String>>("status").unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, row_get_columns, select_aliases_all, serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("statistic_show_top_unit_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 3] = [
        "statisticshow_filter_topUnitMonth_list_id_next_count",
        "statisticshow_filter_topUnitMonth_list_id_prev_count",
        "statisticshow_topUnit_name_year_month",
    ];

    /// 目标投影：5 列，其中 unit_id 只服务 WHERE。
    const ALIASES: [&str; 5] = ["id", "month", "status", "unit_id", "year"];

    fn handler_body(name: &str) -> &'static str {
        let needle = format!("async fn {name}(");
        let start = LIB_SRC
            .find(&needle)
            .unwrap_or_else(|| panic!("源码中找不到函数 {name}"));
        let rest = &LIB_SRC[start..];
        let end = rest[1..]
            .find("\npub async fn ")
            .map(|i| i + 1)
            .unwrap_or(rest.len());
        &rest[..end]
    }

    fn target_projection(name: &str) -> Vec<String> {
        let sets = select_aliases_all(handler_body(name), "SELECT ", " FROM ");
        sets.iter()
            .find(|aliases| aliases.iter().any(|a| a == "unit_id"))
            .unwrap_or_else(|| panic!("{name}: 找不到含 unit_id 的数据投影，实际 {sets:?}"))
            .clone()
    }

    /// 契约一：serde 键 == SELECT 别名集合（unit_id 为 WHERE 辅助列）。
    #[test]
    fn dto_contract_top_unit_fields_match_select() {
        let keys = serialized_keys(&StatisticShowTopUnitRow::default());
        assert_eq!(keys, ["id", "month", "status", "year"]);
        for name in FUNCS {
            assert_fields_match_aliases(&keys, &target_projection(name), &["unitId"]);
        }
    }

    /// 契约二：投影形状稳定（恰好 5 列，不增不减）。
    #[test]
    fn dto_contract_top_unit_projection_is_stable() {
        let mut expected: Vec<String> = ALIASES.iter().map(|s| s.to_string()).collect();
        expected.sort();
        for name in FUNCS {
            let mut actual = target_projection(name);
            actual.sort();
            assert_eq!(actual, expected, "{name}: 投影漂移");
        }
    }

    /// 契约三：from_row 读的列 == DTO 字段。
    #[test]
    fn dto_contract_top_unit_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 StatisticShowTopUnitRow::from_row")..];
        assert_eq!(row_get_columns(from), ["id", "month", "status", "year"]);
    }

    /// 契约四：逐字段 NULL 语义（4 字段 NULL→""）。
    #[test]
    fn dto_contract_top_unit_null_semantics() {
        let v = serde_json::to_value(StatisticShowTopUnitRow::default()).expect("DTO 必须可序列化");
        assert_eq!(
            &v,
            &serde_json::json!({"id": "", "year": "", "month": "", "status": ""}),
            "各字段 NULL 语义不符手写代码"
        );
    }

    /// 契约五：每个目标 handler 恰好 1 次 from_row。
    #[test]
    fn dto_contract_top_unit_handlers_use_dto() {
        for name in FUNCS {
            assert_eq!(
                handler_body(name)
                    .matches("StatisticShowTopUnitRow::from_row(")
                    .count(),
                1,
                "{name}: 目标 handler 必须恰好调用 1 次 StatisticShowTopUnitRow::from_row"
            );
        }
    }
}
