// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_attendance_statisticshow 的 3 键统计行 DTO（id/personId/unitId）。
//! 对应 lib.rs 中 statisticshow_persons_unit_subnested_name_year_month /
//! statisticshow_persons_unit_name_year_month /
//! statisticshow_unit_subnested_name_year_month 共 3 处同形状的
//! Map::from_iter 手写映射。
//!
//! 本轮真实收益（投影收窄 + 复用≥3）：三处 SELECT 原投影 6 列
//! （id, person_id, unit_id, year, month, status），手写映射只读 3 键。
//! `status` 从未被消费（WHERE 只用 unit_id / year / month / person_id，
//! ORDER BY 只用 person_id），三处各删 1 列；`year` / `month` 仍被 WHERE 使用，
//! 按口径保留。同一 3 键形状被手抄 3 遍，收敛后只有一处定义。
//!
//! NULL 语义与手写代码一致：3 字段均为 NULL→""
//!（row.get::<Option<String>>().unwrap_or_default()）。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct StatisticShowUnitRow {
    pub id: String,
    #[serde(rename = "personId")]
    pub person_id: String,
    #[serde(rename = "unitId")]
    pub unit_id: String,
}

impl StatisticShowUnitRow {
    /// 从一行 3 列（id, person_id, unit_id）的 SELECT 结果构造 DTO。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            person_id: row
                .get::<_, Option<String>>("person_id")
                .unwrap_or_default(),
            unit_id: row.get::<_, Option<String>>("unit_id").unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, row_get_columns, select_aliases_all, serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("statistic_show_unit_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 3] = [
        "statisticshow_persons_unit_subnested_name_year_month",
        "statisticshow_persons_unit_name_year_month",
        "statisticshow_unit_subnested_name_year_month",
    ];

    /// 目标投影：收窄后恰好 5 列（3 个 DTO 列 + WHERE 依赖的 year/month）。
    const ALIASES: [&str; 5] = ["id", "month", "person_id", "unit_id", "year"];

    /// 截取单个 handler 的源码：从函数签名到下一个 `pub async fn`。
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

    /// 契约一：serde 键（camelCase）== SELECT 别名集合（year/month/status 为辅助列）。
    #[test]
    fn dto_contract_statistic_show_unit_fields_match_select() {
        let keys = serialized_keys(&StatisticShowUnitRow::default());
        assert_eq!(keys, ["id", "personId", "unitId"]);
        for name in FUNCS {
            assert_fields_match_aliases(
                &keys,
                &target_projection(name),
                &["year", "month", "status"],
            );
        }
    }

    /// 契约二（可证伪收益）：投影必须已收窄，不再带未被消费的 status。
    ///
    /// 迁移前是 6 列，本断言必红。
    #[test]
    fn dto_contract_statistic_show_unit_projection_narrowed() {
        for name in FUNCS {
            let target = target_projection(name);
            assert!(
                !target.iter().any(|a| a == "status"),
                "{name}: SELECT 仍投影未被消费的 status，收窄收益丢失：{target:?}"
            );
            let mut actual = target;
            actual.sort();
            let mut expected: Vec<String> = ALIASES.iter().map(|s| s.to_string()).collect();
            expected.sort();
            assert_eq!(
                actual, expected,
                "{name}: 投影必须是 3 个 DTO 列 + WHERE 依赖的 year/month"
            );
        }
    }

    /// 契约三：from_row 读的列 == DTO 字段。
    #[test]
    fn dto_contract_statistic_show_unit_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 StatisticShowUnitRow::from_row")..];
        assert_eq!(row_get_columns(from), ["id", "person_id", "unit_id"]);
    }

    /// 契约四：逐字段 NULL 语义（3 字段 NULL→""）。
    #[test]
    fn dto_contract_statistic_show_unit_null_semantics() {
        let v = serde_json::to_value(StatisticShowUnitRow::default()).expect("DTO 必须可序列化");
        assert_eq!(
            &v,
            &serde_json::json!({"id": "", "personId": "", "unitId": ""}),
            "各字段 NULL 语义不符手写代码"
        );
        // 回归保护：任一字段回退成 Option<String>，默认值就会变成 null。
        assert_eq!(
            serde_json::to_value(Option::<String>::None).expect("None 必须可序列化"),
            serde_json::json!(null),
            "回归保护：Option::None 必须序列化为 null"
        );
    }

    /// 契约五：3 处 handler 全部走 DTO，各恰好 1 次，且无手写 camelCase 残留。
    #[test]
    fn dto_contract_statistic_show_unit_handlers_use_dto() {
        assert_eq!(
            LIB_SRC.matches("StatisticShowUnitRow::from_row(").count(),
            FUNCS.len(),
            "3 处同形映射必须全部走 StatisticShowUnitRow"
        );
        for name in FUNCS {
            let body = handler_body(name);
            assert_eq!(
                body.matches("StatisticShowUnitRow::from_row(").count(),
                1,
                "{name}: 目标 handler 必须恰好调用 1 次 StatisticShowUnitRow::from_row"
            );
            for key in ["\"personId\".to_string()", "\"unitId\".to_string()"] {
                assert!(
                    !body.contains(key),
                    "{name}: 仍残留手写 camelCase 行映射（{key}）"
                );
            }
        }
    }
}
