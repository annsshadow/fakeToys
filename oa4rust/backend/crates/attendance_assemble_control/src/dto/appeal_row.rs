// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_attendance_appeal_info 的 3 键申诉行 DTO（id/personId/status）。
//! 对应 lib.rs 中 attendanceappealInfo_filter_list_id_next_count /
//! attendanceappealInfo_filter_list_id_prev_count /
//! attendanceappealInfo_manager_list_id_next_count 共 3 处同形状的
//! Map::from_iter 手写映射。
//!
//! 本轮真实收益（投影收窄 + 复用≥3）：三处 SELECT 原投影 5 列
//! （id, person_id, appeal_status, creator, create_time），映射只读 3 键。
//! - create_time 是 keyset 游标的排序键（WHERE/ORDER BY 由 keyset helper 生成），保留；
//! - next / prev 两处 WHERE 不用 creator（归属走 person_id），creator 从未被消费，
//!   两处各删 1 列；
//! - manager 一处 WHERE 有 `creator = 'manager'`，creator 保留。
//!
//! NULL 语义与手写代码一致：3 字段均为 NULL→""
//!（row.get::<Option<String>>().unwrap_or_default()）。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub(crate) struct AppealRow {
    pub id: String,
    #[serde(rename = "personId")]
    pub person_id: String,
    #[serde(rename = "status")]
    pub status: String,
}

impl AppealRow {
    /// 从一行 3 列（id, person_id, appeal_status）的 SELECT 结果构造 DTO。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            person_id: row
                .get::<_, Option<String>>("person_id")
                .unwrap_or_default(),
            status: row
                .get::<_, Option<String>>("appeal_status")
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, row_get_columns, select_aliases_all, serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("appeal_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    /// (handler, 该 SELECT 保留的辅助列)。
    const FUNCS: [(&str, &[&str]); 3] = [
        (
            "attendanceappealInfo_filter_list_id_next_count",
            &["createTime"],
        ),
        (
            "attendanceappealInfo_filter_list_id_prev_count",
            &["createTime"],
        ),
        (
            "attendanceappealInfo_manager_list_id_next_count",
            &["creator", "createTime"],
        ),
    ];

    /// 目标投影里必须被 DTO 覆盖的列（legacy 别名原文）。
    const ALIASES: [&str; 3] = ["appeal_status", "id", "person_id"];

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
            .find(|aliases| aliases.iter().any(|a| a == "appeal_status"))
            .unwrap_or_else(|| panic!("{name}: 找不到含 appeal_status 的数据投影，实际 {sets:?}"))
            .clone()
    }

    /// 契约一：serde 键 == SELECT 别名集合（辅助列由 aux 标注）。
    ///
    /// 唯一的重命名是 `appeal_status` → JSON 键 `status`（legacy 契约），
    /// 比对前先把别名归一成 DTO 键名，并单独断言该重命名确实存在。
    #[test]
    fn dto_contract_appeal_fields_match_select() {
        let keys = serialized_keys(&AppealRow::default());
        assert_eq!(keys, ["id", "personId", "status"]);
        for (name, aux) in FUNCS {
            let aliases: Vec<String> = target_projection(name)
                .into_iter()
                .map(|a| {
                    if a == "appeal_status" {
                        "status".to_string()
                    } else {
                        a
                    }
                })
                .collect();
            assert!(
                aliases.iter().any(|a| a == "status"),
                "{name}: SELECT 必须投影 appeal_status（rename 为 status）"
            );
            assert_fields_match_aliases(&keys, &aliases, aux);
        }
    }

    /// 契约二（可证伪收益）：next / prev 的投影不再带未被消费的 creator。
    #[test]
    fn dto_contract_appeal_projection_narrowed() {
        for name in [
            "attendanceappealInfo_filter_list_id_next_count",
            "attendanceappealInfo_filter_list_id_prev_count",
        ] {
            let target = target_projection(name);
            assert!(
                !target.iter().any(|a| a == "creator"),
                "{name}: SELECT 仍投影未被消费的 creator，收窄收益丢失：{target:?}"
            );
            let mut expected = ALIASES.to_vec();
            expected.push("create_time");
            let mut actual: Vec<String> = target;
            actual.sort();
            let mut expected: Vec<String> = expected.iter().map(|s| s.to_string()).collect();
            expected.sort();
            assert_eq!(
                actual, expected,
                "{name}: 投影必须恰好是 3 个 DTO 列 + create_time"
            );
        }
    }

    /// 契约三：from_row 读的列 == DTO 字段。
    #[test]
    fn dto_contract_appeal_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 AppealRow::from_row")..];
        assert_eq!(row_get_columns(from), ["appeal_status", "id", "person_id"]);
    }

    /// 契约四：逐字段 NULL 语义（3 字段 NULL→""）。
    #[test]
    fn dto_contract_appeal_null_semantics() {
        let v = serde_json::to_value(AppealRow::default()).expect("DTO 必须可序列化");
        assert_eq!(
            &v,
            &serde_json::json!({"id": "", "personId": "", "status": ""}),
            "各字段 NULL 语义不符手写代码"
        );
        assert_eq!(
            serde_json::to_value(Option::<String>::None).expect("None 必须可序列化"),
            serde_json::json!(null),
            "回归保护：Option::None 必须序列化为 null"
        );
    }

    /// 契约五：每个目标 handler 恰好 1 次 from_row，且无手写 camelCase 残留。
    #[test]
    fn dto_contract_appeal_handlers_use_dto() {
        for (name, _) in FUNCS {
            let body = handler_body(name);
            assert_eq!(
                body.matches("AppealRow::from_row(").count(),
                1,
                "{name}: 目标 handler 必须恰好调用 1 次 AppealRow::from_row"
            );
            for key in ["\"personId\".to_string()", "\"status\".to_string()"] {
                assert!(
                    !body.contains(key),
                    "{name}: 仍残留手写 camelCase 行映射（{key}）"
                );
            }
        }
    }
}
