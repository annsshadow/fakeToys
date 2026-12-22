// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_attendance_v2_shift 的 6 键班次行 DTO
//! （id/shiftName/onDutyTime/offDutyTime/workTime/serialNo）。
//! 对应 lib.rs 中 v2_shift_get / v2_shift_list_page_size 共 2 处同形状的
//! Map::from_iter 手写映射。
//!
//! 本轮真实收益（投影收窄）：v2_shift_get 的 SELECT 原投影 10 列
//! （id, shift_name, on_duty_time, off_duty_time, work_time, serial_no,
//! properties_json, operator, create_time, update_time），映射只读 6 键；
//! properties_json / operator / create_time / update_time 从未被该 handler
//! 消费（WHERE 只有 id，无 ORDER BY，无 JOIN），全部删除。
//! v2_shift_list_page_size 的投影本来就是这 6 列，无需改动。
//!
//! 键映射表（旧手写 → DTO）：id→id、shiftName→shiftName、onDutyTime→onDutyTime、
//! offDutyTime→offDutyTime、workTime→workTime、serialNo→serialNo（无重命名）。
//!
//! NULL 语义与手写代码逐字段一致：
//! - `id`：裸 `row.get`（推断 String），NULL 会 panic；保持原样；
//! - `shift_name` / `on_duty_time` / `off_duty_time`：`Option<String>` + `unwrap_or_default()`，NULL → `""`；
//! - `work_time`：`Option<i32>` + `unwrap_or(0)`，输出 JSON number；
//! - `serial_no`：`Option<i64>` + `unwrap_or(0)`，输出 JSON number。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub(crate) struct ShiftRow {
    pub id: String,
    #[serde(rename = "shiftName")]
    pub shift_name: String,
    #[serde(rename = "onDutyTime")]
    pub on_duty_time: String,
    #[serde(rename = "offDutyTime")]
    pub off_duty_time: String,
    #[serde(rename = "workTime")]
    pub work_time: i32,
    #[serde(rename = "serialNo")]
    pub serial_no: i64,
}

impl ShiftRow {
    /// 从一行 6 列（id, shift_name, on_duty_time, off_duty_time, work_time, serial_no）构造。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            shift_name: row
                .get::<_, Option<String>>("shift_name")
                .unwrap_or_default(),
            on_duty_time: row
                .get::<_, Option<String>>("on_duty_time")
                .unwrap_or_default(),
            off_duty_time: row
                .get::<_, Option<String>>("off_duty_time")
                .unwrap_or_default(),
            work_time: row.get::<_, Option<i32>>("work_time").unwrap_or(0),
            serial_no: row.get::<_, Option<i64>>("serial_no").unwrap_or(0),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, row_get_columns, select_aliases_all, serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("shift_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 2] = ["v2_shift_get", "v2_shift_list_page_size"];

    /// 目标投影：恰好 6 列（legacy 别名原文）。
    const ALIASES: [&str; 6] = [
        "id",
        "off_duty_time",
        "on_duty_time",
        "serial_no",
        "shift_name",
        "work_time",
    ];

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
            .find(|aliases| aliases.iter().any(|a| a == "shift_name"))
            .unwrap_or_else(|| panic!("{name}: 找不到含 shift_name 的数据投影，实际 {sets:?}"))
            .clone()
    }

    /// 契约一：serde 键 == SELECT 别名集合（无重命名）。
    #[test]
    fn dto_contract_shift_fields_match_select() {
        let keys = serialized_keys(&ShiftRow::default());
        assert_eq!(
            keys,
            [
                "id",
                "offDutyTime",
                "onDutyTime",
                "serialNo",
                "shiftName",
                "workTime"
            ]
        );
        for name in FUNCS {
            assert_fields_match_aliases(&keys, &target_projection(name), &[]);
        }
    }

    /// 契约二（可证伪收益）：两处投影都恰好是 DTO 消费的 6 列；
    /// v2_shift_get 不得再带 properties_json / operator / create_time / update_time。
    #[test]
    fn dto_contract_shift_projection_narrowed() {
        for name in FUNCS {
            let target = target_projection(name);
            for col in ["properties_json", "operator", "create_time", "update_time"] {
                assert!(
                    !target.iter().any(|a| a == col),
                    "{name}: SELECT 仍投影未被消费的 {col}，收窄收益丢失：{target:?}"
                );
            }
            let mut actual = target;
            actual.sort();
            let mut expected: Vec<String> = ALIASES.iter().map(|s| s.to_string()).collect();
            expected.sort();
            assert_eq!(actual, expected, "{name}: 投影必须恰好是 6 列");
        }
    }

    /// 契约三：from_row 读的列 == DTO 字段。
    #[test]
    fn dto_contract_shift_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 ShiftRow::from_row")..];
        assert_eq!(
            row_get_columns(from),
            [
                "id",
                "off_duty_time",
                "on_duty_time",
                "serial_no",
                "shift_name",
                "work_time"
            ]
        );
    }

    /// 契约四：逐字段 NULL 语义（文本 NULL→""，数值 NULL→0 且仍为 number）。
    #[test]
    fn dto_contract_shift_null_semantics() {
        let v = serde_json::to_value(ShiftRow::default()).expect("DTO 必须可序列化");
        assert_eq!(
            &v,
            &serde_json::json!({
                "id": "",
                "shiftName": "",
                "onDutyTime": "",
                "offDutyTime": "",
                "workTime": 0,
                "serialNo": 0,
            }),
            "各字段 NULL 语义不符手写代码"
        );
        assert!(v["workTime"].is_number() && v["serialNo"].is_number());
    }

    /// 契约五：每个目标 handler 恰好 1 次 from_row，且无手写 camelCase 残留。
    #[test]
    fn dto_contract_shift_handlers_use_dto() {
        for name in FUNCS {
            let body = handler_body(name);
            assert_eq!(
                body.matches("ShiftRow::from_row(").count(),
                1,
                "{name}: 目标 handler 必须恰好调用 1 次 ShiftRow::from_row"
            );
            for key in ["\"shiftName\".to_string()", "\"serialNo\".to_string()"] {
                assert!(
                    !body.contains(key),
                    "{name}: 仍残留手写 camelCase 行映射（{key}）"
                );
            }
        }
    }
}
