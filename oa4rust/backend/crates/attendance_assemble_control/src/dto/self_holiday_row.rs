// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_attendance_selfholiday 的 4 键请假行 DTO（id/personId/holidayDate/reason）。
//! 对应 lib.rs 中 attendanceselfholiday_list_all / attendanceselfholiday_id /
//! selfholidaysimple_docId_docId 共 3 处同形状的 Map::from_iter 手写映射。
//!
//! 本轮真实收益（投影收窄 + 复用≥3）：
//! - list_all 与 id 的 SELECT 原投影 6 列（id, person_id, holiday_date, reason,
//!   creator, create_time），手写映射只读 4 键：creator / create_time 从未被消费
//!   （list_all 的 ORDER BY 是 holiday_date，id 的 WHERE 走 owner_scope(person_id)）。
//!   收窄后两处各删 2 列；selfholidaysimple 本来就是 4 列，无列可删。
//! - 同一 4 键形状被手抄 3 遍，收敛后只有一处定义。
//!
//! NULL 语义与手写代码一致：4 字段均为 NULL→""
//!（row.get::<Option<String>>().unwrap_or_default()）。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct SelfHolidayRow {
    pub id: String,
    #[serde(rename = "personId")]
    pub person_id: String,
    #[serde(rename = "holidayDate")]
    pub holiday_date: String,
    pub reason: String,
}

impl SelfHolidayRow {
    /// 从一行 4 列（id, person_id, holiday_date, reason）的 SELECT 结果构造 DTO。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            person_id: row
                .get::<_, Option<String>>("person_id")
                .unwrap_or_default(),
            holiday_date: row
                .get::<_, Option<String>>("holiday_date")
                .unwrap_or_default(),
            reason: row.get::<_, Option<String>>("reason").unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, row_get_columns, select_aliases_all, serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("self_holiday_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 3] = [
        "attendanceselfholiday_list_all",
        "attendanceselfholiday_id",
        "selfholidaysimple_docId_docId",
    ];

    /// 目标投影：恰好 4 列（legacy 别名原文）。
    const ALIASES: [&str; 4] = ["holiday_date", "id", "person_id", "reason"];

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

    fn target_projection(name: &str) -> Vec<String> {
        let sets = select_aliases_all(handler_body(name), "SELECT ", " FROM ");
        sets.iter()
            .find(|aliases| aliases.iter().any(|a| a == "holiday_date"))
            .unwrap_or_else(|| panic!("{name}: 找不到含 holiday_date 的数据投影，实际 {sets:?}"))
            .clone()
    }

    /// 契约一：serde 键（camelCase）必须与目标 SELECT 投影一一对应。
    #[test]
    fn dto_contract_self_holiday_fields_match_select() {
        let keys = serialized_keys(&SelfHolidayRow::default());
        assert_eq!(keys, ["holidayDate", "id", "personId", "reason"]);
        for name in FUNCS {
            assert_fields_match_aliases(&keys, &target_projection(name), &[]);
        }
    }

    /// 契约二（可证伪收益）：投影必须已收窄，不再带未被消费的 creator/create_time。
    ///
    /// 迁移前 list_all 与 id 的投影是 6 列，本断言必红。
    #[test]
    fn dto_contract_self_holiday_projection_narrowed() {
        for name in FUNCS {
            let target = target_projection(name);
            assert!(
                !target.iter().any(|a| a == "creator"),
                "{name}: SELECT 仍投影未被消费的 creator，收窄收益丢失：{target:?}"
            );
            assert!(
                !target.iter().any(|a| a == "create_time"),
                "{name}: SELECT 仍投影未被消费的 create_time，收窄收益丢失：{target:?}"
            );
            let mut actual = target;
            actual.sort();
            let mut expected: Vec<String> = ALIASES.iter().map(|s| s.to_string()).collect();
            expected.sort();
            assert_eq!(
                actual, expected,
                "{name}: 投影必须恰好是被消费的 4 列，不得多也不得少"
            );
        }
    }

    /// 契约三：from_row 只能读这 4 个真实列。
    #[test]
    fn dto_contract_self_holiday_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 SelfHolidayRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["holiday_date", "id", "person_id", "reason"],
            "from_row 读的列必须与收窄后的 SELECT 投影一致"
        );
        assert_eq!(ALIASES.len(), cols.len(), "目标列数必须一致");
    }

    /// 契约四：逐字段 NULL 语义（4 字段 NULL→""）。
    #[test]
    fn dto_contract_self_holiday_null_semantics() {
        let v = serde_json::to_value(SelfHolidayRow::default()).expect("DTO 必须可序列化");
        assert_eq!(
            &v,
            &serde_json::json!({
                "id": "",
                "personId": "",
                "holidayDate": "",
                "reason": "",
            }),
            "各字段 NULL 语义不符手写代码"
        );
        // 回归保护：任一字段回退成 Option<String>，默认值就会变成 null。
        assert_eq!(
            serde_json::to_value(Option::<String>::None).expect("None 必须可序列化"),
            serde_json::json!(null),
            "回归保护：Option::None 必须序列化为 null"
        );
    }

    /// 契约五：每个目标 handler 恰好调用 1 次 from_row，且不再保留手写 camelCase 映射。
    #[test]
    fn dto_contract_self_holiday_handlers_use_dto() {
        for name in FUNCS {
            let body = handler_body(name);
            assert_eq!(
                body.matches("SelfHolidayRow::from_row(").count(),
                1,
                "{name}: 目标 handler 必须恰好调用 1 次 SelfHolidayRow::from_row"
            );
            for key in ["\"personId\".to_string()", "\"holidayDate\".to_string()"] {
                assert!(
                    !body.contains(key),
                    "{name}: 仍残留手写 camelCase 行映射（{key}）"
                );
            }
        }
    }
}
