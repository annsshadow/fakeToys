// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_attendance_workday_config 的 3 键工作日配置行 DTO（id/workDate/isWorkday）。
//! 对应 lib.rs 中 attendanceworkdayconfig_filter / attendanceworkdayconfig_list_all /
//! attendanceworkdayconfig_id 共 3 处同形状的 Map::from_iter 手写映射。
//!
//! 本轮真实收益：三处 SELECT 投影都带了手写映射从不读取的列
//!（filter 的 creator；list_all / id 的 creator + create_time），全部收窄掉；
//! `id` 的 WHERE 经 owner_scope 依赖 creator 列，故该处保留 creator 投影
//!（作为 DTO 之外的辅助别名）。create_time 三处均无 WHERE/ORDER BY 依赖。
//!
//! NULL 语义与手写代码一致：id / work_date 为 NULL→""，
//! is_workday 为 NULL→false（row.get::<Option<bool>>().unwrap_or(false)）。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct WorkdayConfigRow {
    pub id: String,
    #[serde(rename = "workDate")]
    pub work_date: String,
    #[serde(rename = "isWorkday")]
    pub is_workday: bool,
}

impl WorkdayConfigRow {
    /// 从一行 3 列（id, work_date, is_workday）的 SELECT 结果构造 DTO。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            work_date: row
                .get::<_, Option<String>>("work_date")
                .unwrap_or_default(),
            is_workday: row.get::<_, Option<bool>>("is_workday").unwrap_or(false),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, row_get_columns, select_aliases_all, serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("workday_config_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    /// (handler, 该 SELECT 是否允许保留 creator 辅助列)。
    ///
    /// `attendanceworkdayconfig_id` 的 WHERE 由 owner_scope 构造，依赖 creator 列，
    /// 按口径保留；filter / list_all 的 creator 从未被消费，必须删掉。
    const FUNCS: [(&str, bool); 3] = [
        ("attendanceworkdayconfig_filter", false),
        ("attendanceworkdayconfig_list_all", false),
        ("attendanceworkdayconfig_id", true),
    ];

    /// 目标投影：恰好 3 列（legacy 别名原文）。
    const ALIASES: [&str; 3] = ["id", "is_workday", "work_date"];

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
            .find(|aliases| aliases.iter().any(|a| a == "is_workday"))
            .unwrap_or_else(|| panic!("{name}: 找不到含 is_workday 的数据投影，实际 {sets:?}"))
            .clone()
    }

    /// 契约一：serde 键（camelCase）必须与目标 SELECT 投影一一对应。
    #[test]
    fn dto_contract_workday_config_fields_match_select() {
        let keys = serialized_keys(&WorkdayConfigRow::default());
        assert_eq!(keys, ["id", "isWorkday", "workDate"]);
        for (name, allow_creator) in FUNCS {
            let target = target_projection(name);
            let aux: &[&str] = if allow_creator { &["creator"] } else { &[] };
            assert_fields_match_aliases(&keys, &target, aux);
        }
    }

    /// 契约二（可证伪收益）：投影必须已收窄，不再带未被消费的 create_time，
    /// 也不带（除 `id` 外）未被消费的 creator。
    #[test]
    fn dto_contract_workday_config_projection_narrowed() {
        for (name, allow_creator) in FUNCS {
            let target = target_projection(name);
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
    fn dto_contract_workday_config_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 WorkdayConfigRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["id", "is_workday", "work_date"],
            "from_row 读的列必须与收窄后的 SELECT 投影一致"
        );
        assert_eq!(ALIASES.len(), cols.len(), "目标列数必须一致");
    }

    /// 契约四：逐字段 NULL 语义（文本 NULL→""，布尔 NULL→false）。
    #[test]
    fn dto_contract_workday_config_null_semantics() {
        let v = serde_json::to_value(WorkdayConfigRow::default()).expect("DTO 必须可序列化");
        assert_eq!(
            &v,
            &serde_json::json!({"id": "", "workDate": "", "isWorkday": false}),
            "各字段 NULL 语义不符手写代码"
        );
        // 回归保护：一旦某个文本字段回退成 Option<String>，默认值会变成 null。
        assert_eq!(
            serde_json::to_value(Option::<String>::None).expect("None 必须可序列化"),
            serde_json::json!(null),
            "回归保护：Option::None 必须序列化为 null"
        );
    }

    /// 契约五：每个目标 handler 都必须经由 DTO 输出，且不再保留手写 camelCase 映射。
    #[test]
    fn dto_contract_workday_config_handlers_use_dto() {
        for (name, _) in FUNCS {
            let body = handler_body(name);
            let used = body.matches("WorkdayConfigRow::from_row(").count();
            assert_eq!(
                used, 1,
                "{name}: 目标 handler 必须恰好调用 1 次 WorkdayConfigRow::from_row"
            );
            assert!(
                !body.contains("\"isWorkday\".to_string()"),
                "{name}: 仍残留手写 camelCase 行映射"
            );
        }
    }
}
