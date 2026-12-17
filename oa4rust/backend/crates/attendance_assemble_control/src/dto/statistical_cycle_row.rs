// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_attendance_statistical_cycle 的 4 键统计周期行 DTO（id/year/month/cycleStatus）。
//! 对应 lib.rs 中 attendancestatisticalcycle_cycleDetail_year_month /
//! attendancestatisticalcycle_list_all / attendancestatisticalcycle_id
//! 共 3 处同形状的 Map::from_iter 手写映射。
//!
//! 本轮真实收益：三处 SELECT 原本投影 6 列（id, year, month, cycle_status,
//! creator, create_time），但手写映射只读取 4 键，create_time 是从未被消费的
//! 多余列（list_all 的 ORDER BY 只按 year/month/id，不依赖它）；`id` 之外的两处
//! creator 也从未被消费。收窄后 create_time 全部删除，cycleDetail / list_all 的
//! creator 一并删除；`id` 的 WHERE 经 owner_scope 依赖 creator 列，故该处保留
//! creator 投影（作为 DTO 之外的辅助别名）。
//!
//! NULL 语义与手写代码一致：4 字段均为 NULL→""（row.get::<Option<String>>().unwrap_or_default()）。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct StatisticalCycleRow {
    pub id: String,
    pub year: String,
    pub month: String,
    #[serde(rename = "cycleStatus")]
    pub cycle_status: String,
}

impl StatisticalCycleRow {
    /// 从一行 4 列（id, year, month, cycle_status）的 SELECT 结果构造 DTO。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            year: row.get::<_, Option<String>>("year").unwrap_or_default(),
            month: row.get::<_, Option<String>>("month").unwrap_or_default(),
            cycle_status: row
                .get::<_, Option<String>>("cycle_status")
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, assert_legacy_null_semantics, row_get_columns,
        select_aliases_all, serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("statistical_cycle_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    /// (handler, 该 SELECT 是否允许保留 creator 辅助列)。
    ///
    /// `attendancestatisticalcycle_id` 的 WHERE 由 owner_scope 构造，依赖 creator
    /// 列，故按口径保留；其余两处 creator 从未被消费，必须删掉。
    const FUNCS: [(&str, bool); 3] = [
        ("attendancestatisticalcycle_cycleDetail_year_month", false),
        ("attendancestatisticalcycle_list_all", false),
        ("attendancestatisticalcycle_id", true),
    ];

    /// 目标投影：恰好 4 列（legacy 别名原文）。
    const ALIASES: [&str; 4] = ["cycle_status", "id", "month", "year"];

    /// 截取单个 handler 的源码：从函数签名到下一个 `pub async fn`。
    ///
    /// 本文件的函数之间没有 `#[allow(non_snake_case)]` 属性，不能用共享
    /// `function_body` 的属性边界，否则会一路吃到文件尾、把别的 SELECT 也算进来。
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

    /// 契约一：serde 键（camelCase）必须与目标 SELECT 投影一一对应。
    #[test]
    fn dto_contract_statistical_cycle_fields_match_select() {
        let keys = serialized_keys(&StatisticalCycleRow::default());
        for (name, allow_creator) in FUNCS {
            let sets = select_aliases_all(handler_body(name), "SELECT ", " FROM ");
            let target = sets
                .iter()
                .find(|aliases| aliases.iter().any(|a| a == "cycle_status"))
                .unwrap_or_else(|| {
                    panic!("{name}: 找不到含 cycle_status 的数据投影，实际 {sets:?}")
                });
            let aux: &[&str] = if allow_creator { &["creator"] } else { &[] };
            assert_fields_match_aliases(&keys, target, aux);
        }
    }

    /// 契约二（可证伪收益）：投影必须已收窄，不再带未被消费的 create_time，
    /// 也不带（除 `id` 外）未被消费的 creator。
    #[test]
    fn dto_contract_statistical_cycle_projection_narrowed() {
        for (name, allow_creator) in FUNCS {
            let sets = select_aliases_all(handler_body(name), "SELECT ", " FROM ");
            let target = sets
                .iter()
                .find(|aliases| aliases.iter().any(|a| a == "cycle_status"))
                .unwrap_or_else(|| {
                    panic!("{name}: 找不到含 cycle_status 的数据投影，实际 {sets:?}")
                });
            assert!(
                !target.iter().any(|a| a == "create_time"),
                "{name}: SELECT 仍投影未被消费的 create_time，收窄收益丢失：{target:?}"
            );
            if !allow_creator {
                assert!(
                    !target.iter().any(|a| a == "creator"),
                    "{name}: SELECT 仍投影未被消费的 creator，收窄收益丢失：{target:?}"
                );
            }
            let mut expected = ALIASES.to_vec();
            if allow_creator {
                expected.push("creator");
            }
            expected.sort();
            let mut actual = target.clone();
            actual.sort();
            assert_eq!(
                actual, expected,
                "{name}: 投影必须恰好是被消费的列（+ 允许的辅助列），不得多也不得少"
            );
        }
    }

    /// 契约三：from_row 只能读这 4 个真实列。
    #[test]
    fn dto_contract_statistical_cycle_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 StatisticalCycleRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["cycle_status", "id", "month", "year"],
            "from_row 读的列必须与收窄后的 4 列 SELECT 投影一致"
        );
        assert_eq!(ALIASES.len(), cols.len(), "目标列数必须一致");
    }

    /// 契约四：逐字段 NULL 语义（4 字段 NULL→""）。
    #[test]
    fn dto_contract_statistical_cycle_null_semantics() {
        assert_legacy_null_semantics::<StatisticalCycleRow>("StatisticalCycleRow");
        let v = serde_json::to_value(StatisticalCycleRow::default()).expect("DTO 必须可序列化");
        assert_eq!(
            &v,
            &serde_json::json!({"id": "", "year": "", "month": "", "cycleStatus": ""}),
            "各字段 NULL 语义不符手写代码"
        );
    }

    /// 契约五：每个目标 handler 都必须经由 DTO 输出，且不再保留手写 camelCase 映射。
    #[test]
    fn dto_contract_statistical_cycle_handlers_use_dto() {
        for (name, _) in FUNCS {
            let body = handler_body(name);
            let used = body.matches("StatisticalCycleRow::from_row(").count();
            assert_eq!(
                used, 1,
                "{name}: 目标 handler 必须恰好调用 1 次 StatisticalCycleRow::from_row"
            );
            assert!(
                !body.contains("\"cycleStatus\".to_string()"),
                "{name}: 仍残留手写 camelCase 行映射"
            );
        }
    }
}
