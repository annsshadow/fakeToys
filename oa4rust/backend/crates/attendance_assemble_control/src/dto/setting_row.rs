// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_attendance_setting 的 4 键配置行 DTO（id/code/name/value）。
//! 对应 lib.rs 中 attendancesetting_code_code / attendancesetting_list_all /
//! attendancesetting_id 共 3 处同形状的 Map::from_iter 手写映射。
//!
//! 本轮真实收益：三处 SELECT 原本投影 6 列（id, code, name, value, creator,
//! create_time），但手写映射只读取 4 键，creator / create_time 是从未被消费的
//! 多余列。收敛为 DTO 的同时把 SELECT 收窄为 4 列，减少无用的列读取与网络传输。
//! creator 仅用于 owner_scope 的 WHERE 权限过滤，收窄投影不影响该语义。
//!
//! NULL 语义与手写代码一致：4 字段均为 NULL→""（row.get::<Option<String>>().unwrap_or_default()）。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct SettingRow {
    pub id: String,
    pub code: String,
    pub name: String,
    pub value: String,
}

impl SettingRow {
    /// 从一行 4 列（id, code, name, value）的 SELECT 结果构造 DTO。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            code: row.get::<_, Option<String>>("code").unwrap_or_default(),
            name: row.get::<_, Option<String>>("name").unwrap_or_default(),
            value: row.get::<_, Option<String>>("value").unwrap_or_default(),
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

    const DTO_SRC: &str = include_str!("setting_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 3] = [
        "attendancesetting_code_code",
        "attendancesetting_list_all",
        "attendancesetting_id",
    ];

    /// 目标投影：恰好 4 列（legacy 别名原文）。
    const ALIASES: [&str; 4] = ["id", "code", "name", "value"];

    /// 契约一：serde 键（camelCase）必须与每个目标函数的 4 列 SELECT 投影一一对应。
    #[test]
    fn dto_contract_setting_fields_match_select() {
        let keys = serialized_keys(&SettingRow::default());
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

    /// 契约二（可证伪收益）：SELECT 投影必须已收窄为 4 列，不得再带从未消费的
    /// creator / create_time 多余列。迁移前投影为 6 列，本断言必红。
    #[test]
    fn dto_contract_setting_projection_narrowed() {
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            let target = sets
                .iter()
                .find(|aliases| aliases.len() == ALIASES.len())
                .unwrap_or_else(|| {
                    panic!("{name}: 投影未收窄到 4 列（creator/create_time 仍冗余），实际 {sets:?}")
                });
            assert_fields_match_aliases(&serialized_keys(&SettingRow::default()), target, &[]);
            for set in &sets {
                assert!(
                    !set.iter().any(|a| a == "creator" || a == "create_time"),
                    "{name}: SELECT 仍投影未消费的 creator/create_time，收窄收益丢失：{set:?}"
                );
            }
        }
    }

    /// 契约三：from_row 只能读这 4 个真实列。
    #[test]
    fn dto_contract_setting_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 SettingRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["code", "id", "name", "value"],
            "from_row 读的列必须与收窄后的 4 列 SELECT 投影一致"
        );
        assert_eq!(ALIASES.len(), cols.len(), "目标列数必须一致");
    }

    /// 契约四：逐字段 NULL 语义（4 字段 NULL→""）。
    #[test]
    fn dto_contract_setting_null_semantics() {
        assert_legacy_null_semantics::<SettingRow>("SettingRow");
        let v = serde_json::to_value(SettingRow::default()).expect("DTO 必须可序列化");
        assert_eq!(
            &v,
            &serde_json::json!({"id": "", "code": "", "name": "", "value": ""}),
            "各字段 NULL 语义不符手写代码"
        );
    }

    /// 契约五：每个目标 handler 都必须经由 SettingRow 输出，且不再保留手写 camelCase 映射。
    #[test]
    fn dto_contract_setting_handlers_use_dto() {
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let used = body.matches("SettingRow::from_row(").count();
            assert_eq!(
                used, 1,
                "{name}: 目标 handler 必须恰好调用 1 次 SettingRow::from_row"
            );
            assert!(
                !body.contains("\"code\".to_string()"),
                "{name}: 仍残留手写 camelCase 行映射"
            );
        }
    }
}
