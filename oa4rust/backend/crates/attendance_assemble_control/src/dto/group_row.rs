// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_attendance_v2_group 的 9 键考勤组行 DTO
//! （id/groupName/checkType/unitList/shiftId/status/participateList/startDate/endDate）。
//! 对应 lib.rs 中 v2_group_get 的行映射（v2_group_update 回读时直接复用
//! v2_group_get，故同一形状服务两个端点）。
//!
//! 本轮真实收益（投影收窄）：v2_group_get 的 SELECT 原投影 17 列
//! （id, group_name, check_type, top_unit, unit_list, shift_id, status,
//! assist_admin_list, participate_list, work_place_id_list, work_date_list,
//! start_date, end_date, operator, creator_person, create_time, update_time），
//! 手写映射只读 9 键；top_unit / assist_admin_list / work_place_id_list /
//! work_date_list / operator / creator_person / create_time / update_time
//! 从未被这个 handler 消费（WHERE 只有 id，无 ORDER BY，无 JOIN），全部删除。
//!
//! NULL 语义与手写代码逐字段一致：
//! - `id`：裸 `row.get`（推断 String），NULL 会 panic；保持原样。
//! - `group_name` / `check_type` / `unit_list` / `shift_id` / `participate_list` /
//!   `start_date` / `end_date`：`Option<String>` + `unwrap_or_default()`，NULL → `""`。
//! - `status`：`Option<i32>` + `unwrap_or(0)`，输出 JSON number（不是字符串）。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GroupRow {
    pub id: String,
    pub group_name: String,
    pub check_type: String,
    pub unit_list: String,
    pub shift_id: String,
    pub status: i32,
    pub participate_list: String,
    pub start_date: String,
    pub end_date: String,
}

impl GroupRow {
    /// 从一行 9 列的 SELECT 结果构造 DTO。
    pub fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            group_name: row
                .get::<_, Option<String>>("group_name")
                .unwrap_or_default(),
            check_type: row
                .get::<_, Option<String>>("check_type")
                .unwrap_or_default(),
            unit_list: row
                .get::<_, Option<String>>("unit_list")
                .unwrap_or_default(),
            shift_id: row.get::<_, Option<String>>("shift_id").unwrap_or_default(),
            status: row.get::<_, Option<i32>>("status").unwrap_or(0),
            participate_list: row
                .get::<_, Option<String>>("participate_list")
                .unwrap_or_default(),
            start_date: row
                .get::<_, Option<String>>("start_date")
                .unwrap_or_default(),
            end_date: row.get::<_, Option<String>>("end_date").unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, row_get_columns, select_aliases_all, serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("group_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    /// 目标投影：恰好 9 列（legacy 别名原文）。
    const ALIASES: [&str; 9] = [
        "check_type",
        "end_date",
        "group_name",
        "id",
        "participate_list",
        "shift_id",
        "start_date",
        "status",
        "unit_list",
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
            .find(|aliases| aliases.iter().any(|a| a == "group_name"))
            .unwrap_or_else(|| panic!("{name}: 找不到含 group_name 的数据投影，实际 {sets:?}"))
            .clone()
    }

    /// 契约一：serde 键（camelCase）== SELECT 别名集合。
    #[test]
    fn dto_contract_group_row_fields_match_select() {
        let keys = serialized_keys(&GroupRow::default());
        assert_eq!(
            keys,
            [
                "checkType",
                "endDate",
                "groupName",
                "id",
                "participateList",
                "shiftId",
                "startDate",
                "status",
                "unitList"
            ]
        );
        assert_fields_match_aliases(&keys, &target_projection("v2_group_get"), &[]);
    }

    /// 契约二（可证伪收益）：投影必须恰好是 DTO 消费的 9 列。
    ///
    /// 迁移前是 17 列（含 top_unit / operator / create_time / update_time 等），本断言必红。
    #[test]
    fn dto_contract_group_row_projection_narrowed() {
        let target = target_projection("v2_group_get");
        let mut actual = target.clone();
        actual.sort();
        let mut expected: Vec<String> = ALIASES.iter().map(|s| s.to_string()).collect();
        expected.sort();
        assert_eq!(
            actual, expected,
            "v2_group_get: SELECT 投影必须恰好是 DTO 消费的列（多余列算收窄收益丢失）：{target:?}"
        );
    }

    /// 契约三：from_row 读的列 == DTO 字段。
    #[test]
    fn dto_contract_group_row_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 GroupRow::from_row")..];
        assert_eq!(row_get_columns(from), ALIASES);
    }

    /// 契约四：逐字段 NULL 语义（文本 NULL→""，status NULL→0）。
    #[test]
    fn dto_contract_group_row_null_semantics() {
        let v = serde_json::to_value(GroupRow::default()).expect("DTO 必须可序列化");
        assert_eq!(
            &v,
            &serde_json::json!({
                "id": "",
                "groupName": "",
                "checkType": "",
                "unitList": "",
                "shiftId": "",
                "status": 0,
                "participateList": "",
                "startDate": "",
                "endDate": "",
            }),
            "各字段 NULL 语义不符手写代码"
        );
        // status 必须是数字 0，不得退化成字符串。
        assert_eq!(v["status"], serde_json::json!(0));
    }

    /// 契约五：v2_group_get 恰好调用 1 次 from_row，且不再保留手写 camelCase 映射。
    #[test]
    fn dto_contract_group_row_handler_uses_dto() {
        let body = handler_body("v2_group_get");
        assert_eq!(
            body.matches("GroupRow::from_row(").count(),
            1,
            "v2_group_get 必须恰好调用 1 次 GroupRow::from_row"
        );
        for key in [
            "\"groupName\".to_string()",
            "\"checkType\".to_string()",
            "\"unitList\".to_string()",
            "\"participateList\".to_string()",
            "\"startDate\".to_string()",
            "\"endDate\".to_string()",
        ] {
            assert!(
                !body.contains(key),
                "v2_group_get: 仍残留手写 camelCase 行映射（{key}）"
            );
        }
    }
}
