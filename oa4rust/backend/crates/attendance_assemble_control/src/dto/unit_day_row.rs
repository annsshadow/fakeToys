// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_attendance_statisticshow 的 4 键单位日行 DTO（id/unitId/workDate/status）。
//! 对应 lib.rs 中 statisticshow_filter_unitDay_list_id_next_count /
//! statisticshow_filter_unitDay_list_id_prev_count /
//! statisticshow_unit_day_name_date 共 3 处同形状的 Map::from_iter 手写映射。
//! SELECT 投影本就精确为 id/unit_id/work_date/status 四列，无需收窄。
//! NULL 语义与手写代码一致：4 字段均为 NULL→""（row.get::<Option<String>>().unwrap_or_default()）。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct UnitDayRow {
    pub id: String,
    #[serde(rename = "unitId")]
    pub unit_id: String,
    #[serde(rename = "workDate")]
    pub work_date: String,
    pub status: String,
}

impl UnitDayRow {
    /// 从一行 4 列（id, unit_id, work_date, status）的 SELECT 结果构造 DTO。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            unit_id: row.get::<_, Option<String>>("unit_id").unwrap_or_default(),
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

    const DTO_SRC: &str = include_str!("unit_day_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 3] = [
        "statisticshow_filter_unitDay_list_id_next_count",
        "statisticshow_filter_unitDay_list_id_prev_count",
        "statisticshow_unit_day_name_date",
    ];

    /// SELECT 投影别名原文（legacy_key 把 snake_case 归一化为 camelCase 键）。
    const ALIASES: [&str; 4] = ["id", "unit_id", "work_date", "status"];

    /// 契约一：serde 键（camelCase）必须与每个目标函数的 4 列 SELECT 投影一一对应。
    #[test]
    fn dto_contract_unit_day_fields_match_select() {
        let keys = serialized_keys(&UnitDayRow::default());
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            let target = sets
                .iter()
                .find(|aliases| aliases.len() == ALIASES.len())
                .unwrap_or_else(|| panic!("{name}: 找不到 4 列数据投影，实际 {sets:?}"));
            assert_fields_match_aliases(&keys, target, &[]);
        }
    }

    /// 契约二：from_row 只能读这 4 个真实列。
    #[test]
    fn dto_contract_unit_day_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 UnitDayRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["id", "status", "unit_id", "work_date"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
        assert_eq!(ALIASES.len(), cols.len(), "目标列数必须一致");
        let mut expected = ALIASES.to_vec();
        expected.sort();
        assert_eq!(cols, expected, "from_row 列集合必须等于目标 SELECT 投影");
    }

    /// 契约三：逐字段 NULL 语义（4 字段 NULL→""）。
    #[test]
    fn dto_contract_unit_day_null_semantics() {
        assert_legacy_null_semantics::<UnitDayRow>("UnitDayRow");
        let v = serde_json::to_value(UnitDayRow::default()).expect("DTO 必须可序列化");
        assert_eq!(
            &v,
            &serde_json::json!({"id": "", "unitId": "", "workDate": "", "status": ""}),
            "各字段 NULL 语义不符手写代码"
        );
    }

    /// 契约四：每个目标 handler 都必须经由 UnitDayRow 输出，不再保留手写 camelCase 映射。
    #[test]
    fn dto_contract_unit_day_handlers_use_dto() {
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let used = body.matches("UnitDayRow::from_row(").count();
            assert_eq!(
                used, 1,
                "{name}: 目标 handler 必须恰好调用 1 次 UnitDayRow::from_row"
            );
            assert!(
                !body.contains("\"unitId\".to_string()"),
                "{name}: 仍残留手写 camelCase 行映射"
            );
            assert!(
                !body.contains("\"workDate\".to_string()"),
                "{name}: 仍残留手写 camelCase 行映射"
            );
        }
    }
}
