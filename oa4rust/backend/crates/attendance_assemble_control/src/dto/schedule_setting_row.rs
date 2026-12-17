// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_attendance_schedule_setting 的 3 键排班设置行 DTO（id/name/settingData）。
//! 对应 lib.rs 中 attendanceschedulesetting_list_all /
//! attendanceschedulesetting_list_topUnit_name / attendanceschedulesetting_id
//! 共 3 处同形状的 Map::from_iter 手写映射。
//!
//! 本轮真实收益：三处 SELECT 都投影了手写映射从不读取的 creator（list_all /
//! topUnit / id 各一处）。收窄后 creator 全部删除；list_all 的 create_time 参与
//! ORDER BY、id 的 creator 参与 WHERE（owner_scope），按口径保留。
//! `attendanceschedulesetting_list_unit_name` 的响应多一个 unitId 键，形状不同，
//! 不套用本 DTO。
//!
//! NULL 语义与手写代码一致：3 字段均为 NULL→""
//!（row.get::<Option<String>>().unwrap_or_default()）。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct ScheduleSettingRow {
    pub id: String,
    pub name: String,
    #[serde(rename = "settingData")]
    pub setting_data: String,
}

impl ScheduleSettingRow {
    /// 从一行 3 列（id, name, setting_data）的 SELECT 结果构造 DTO。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            name: row.get::<_, Option<String>>("name").unwrap_or_default(),
            setting_data: row
                .get::<_, Option<String>>("setting_data")
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, legacy_key, row_get_columns, select_aliases_all,
        serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("schedule_setting_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    /// (handler, 收窄后仍保留的辅助列)。
    ///
    /// list_all 的 create_time 参与 ORDER BY，id 的 creator 参与 WHERE（owner_scope），
    /// 按「不被 WHERE/ORDER BY 依赖才删」的口径保留；其余 creator 一律删除。
    const FUNCS: [(&str, &[&str]); 3] = [
        ("attendanceschedulesetting_list_all", &["create_time"]),
        ("attendanceschedulesetting_list_topUnit_name", &[]),
        ("attendanceschedulesetting_id", &["creator"]),
    ];

    /// 目标投影里必须被 DTO 覆盖的列（legacy 别名原文）。
    const ALIASES: [&str; 3] = ["id", "name", "setting_data"];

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
            .find(|aliases| aliases.iter().any(|a| a == "setting_data"))
            .unwrap_or_else(|| panic!("{name}: 找不到含 setting_data 的数据投影，实际 {sets:?}"))
            .clone()
    }

    /// 契约一：serde 键（camelCase）必须与目标 SELECT 投影一一对应。
    #[test]
    fn dto_contract_schedule_setting_fields_match_select() {
        let keys = serialized_keys(&ScheduleSettingRow::default());
        assert_eq!(keys, ["id", "name", "settingData"]);
        for (name, aux) in FUNCS {
            let target = target_projection(name);
            // assert_fields_match_aliases 内部把别名归一化为 legacy 驼峰键，
            // 辅助列也必须用归一化后的名字（create_time → createTime）。
            let aux_norm: Vec<String> = aux.iter().map(|a| legacy_key(a)).collect();
            let aux_norm: Vec<&str> = aux_norm.iter().map(String::as_str).collect();
            assert_fields_match_aliases(&keys, &target, &aux_norm);
        }
    }

    /// 契约二（可证伪收益）：投影必须已收窄，不再带未被消费的 creator。
    #[test]
    fn dto_contract_schedule_setting_projection_narrowed() {
        for (name, aux) in FUNCS {
            let target = target_projection(name);
            if !aux.contains(&"creator") {
                assert!(
                    !target.iter().any(|a| a == "creator"),
                    "{name}: SELECT 仍投影未被消费的 creator，收窄收益丢失：{target:?}"
                );
            }
            let mut expected: Vec<String> = ALIASES.iter().map(|s| s.to_string()).collect();
            expected.extend(aux.iter().map(|s| s.to_string()));
            expected.sort();
            let mut actual = target;
            actual.sort();
            assert_eq!(
                actual, expected,
                "{name}: 投影必须恰好是被消费的列（+ 允许的辅助列），不得多也不得少"
            );
        }
    }

    /// 契约三：from_row 只能读这 3 个真实列。
    #[test]
    fn dto_contract_schedule_setting_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 ScheduleSettingRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["id", "name", "setting_data"],
            "from_row 读的列必须与收窄后的 SELECT 投影一致"
        );
        assert_eq!(ALIASES.len(), cols.len(), "目标列数必须一致");
    }

    /// 契约四：逐字段 NULL 语义（3 字段 NULL→""）。
    #[test]
    fn dto_contract_schedule_setting_null_semantics() {
        let v = serde_json::to_value(ScheduleSettingRow::default()).expect("DTO 必须可序列化");
        assert_eq!(
            &v,
            &serde_json::json!({"id": "", "name": "", "settingData": ""}),
            "各字段 NULL 语义不符手写代码"
        );
        // 回归保护：任一字段回退成 Option<String>，默认值就会变成 null。
        assert_eq!(
            serde_json::to_value(Option::<String>::None).expect("None 必须可序列化"),
            serde_json::json!(null),
            "回归保护：Option::None 必须序列化为 null"
        );
    }

    /// 契约五：每个目标 handler 都必须经由 DTO 输出，且不再保留手写 camelCase 映射。
    #[test]
    fn dto_contract_schedule_setting_handlers_use_dto() {
        for (name, _) in FUNCS {
            let body = handler_body(name);
            let used = body.matches("ScheduleSettingRow::from_row(").count();
            assert_eq!(
                used, 1,
                "{name}: 目标 handler 必须恰好调用 1 次 ScheduleSettingRow::from_row"
            );
            assert!(
                !body.contains("\"settingData\".to_string()"),
                "{name}: 仍残留手写 camelCase 行映射"
            );
        }
    }
}
