// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 计数响应 `{"count": n}` 的强类型行 DTO。
//!
//! 面上 22 处计数端点（列表总数 / 分页总数 / touch 批量更新条数）此前各自手写
//! `Map::from_iter([("count", Number::from(count))])`，行读取则是
//! `row.get::<_, i64>(0)` 位置索引：投影顺序一变就静默取错列或 panic。
//! 有行来源的 18 处统一到本 DTO（其余 4 处见测试里 `FAMILY` 的说明），行读取
//! 按列名 `count`（PG 对 `COUNT(*)` 的投影名），响应键形状只有一处定义。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 计数端点的一行：`{"count": n}`。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct CountRow {
    /// `COUNT(*)`（int8）；`touch_*` 端点用受影响行数。
    pub count: i64,
}

impl CountRow {
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            count: row.get("count"),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use super::CountRow;
    use crate::dto::contract::{function_body, row_get_columns, select_aliases, serialized_keys};

    // 本文件自身源码，用于核对 from_row 的列来源。
    const DTO_SRC: &str = include_str!("count_row.rs");

    /// 有行来源的计数端点（文件标签、源码、函数名），共 18 处。
    ///
    /// 不含 `touch_*`（count 是 UPDATE 受影响行数，没有 Row）与
    /// `readcompleted_v2_count`（转发给 helper，本函数没有 SELECT）：它们改
    /// 成 DTO 后函数体里不再有可被词法扫描的 Map/json!/from_row，整个 handler
    /// 会从字段清单快照里消失，因此保留字面量 Map。
    const FAMILY: &[(&str, &str, &str)] = &[
        (
            "anonymous.rs",
            include_str!("../anonymous.rs"),
            "anonymous_read_count_credential_core",
        ),
        (
            "anonymous.rs",
            include_str!("../anonymous.rs"),
            "anonymous_task_count_credential_core",
        ),
        ("read.rs", include_str!("../read.rs"), "read_count_filter"),
        (
            "read.rs",
            include_str!("../read.rs"),
            "read_count_credential_core",
        ),
        ("read.rs", include_str!("../read.rs"), "read_v2_count"),
        (
            "readcompleted.rs",
            include_str!("../readcompleted.rs"),
            "readcompleted_count_credential_core",
        ),
        (
            "review.rs",
            include_str!("../review.rs"),
            "review_count_application",
        ),
        (
            "review.rs",
            include_str!("../review.rs"),
            "review_count_person_credential_core",
        ),
        ("review.rs", include_str!("../review.rs"), "review_v2_count"),
        ("task.rs", include_str!("../task.rs"), "task_count_filter"),
        (
            "task.rs",
            include_str!("../task.rs"),
            "task_count_credential_core",
        ),
        (
            "task.rs",
            include_str!("../task.rs"),
            "task_list_count_application_applicationFlag_process_core",
        ),
        ("task.rs", include_str!("../task.rs"), "task_v2_count"),
        (
            "taskcompleted.rs",
            include_str!("../taskcompleted.rs"),
            "taskcompleted_count_credential_core",
        ),
        (
            "taskcompleted.rs",
            include_str!("../taskcompleted.rs"),
            "taskcompleted_v2_count",
        ),
        (
            "work.rs",
            include_str!("../work.rs"),
            "work_count_credential_core",
        ),
        (
            "work.rs",
            include_str!("../work.rs"),
            "work_count_credential_application_appId",
        ),
        (
            "work.rs",
            include_str!("../work.rs"),
            "work_count_credential_application_appId_u2",
        ),
    ];

    /// 手写计数键的特征串：迁移后这 8 个文件里必须一个都不剩。
    const HAND_WRITTEN_COUNT_KEY: &str = "\"count\".to_string()";

    /// serde 键 == SELECT 别名集合。
    ///
    /// `SELECT COUNT(*)` 没有显式 AS，PG 给它的投影名是 `count`；contract 的
    /// `select_aliases` 只做词法别名（"COUNT(*)"），所以这里显式钉住投影原文，
    /// 再断言 DTO 键就是 PG 的隐式列名。
    #[test]
    fn dto_contract_count_row_keys_match_select() {
        let aliases = select_aliases(
            function_body(include_str!("../read.rs"), "read_count_filter"),
            "SELECT ",
            " FROM ",
        );
        assert_eq!(
            aliases,
            vec!["COUNT(*)".to_string()],
            "read_count_filter 的投影必须仍是单列 COUNT(*)"
        );
        let mut keys = serialized_keys(&CountRow::default());
        keys.sort();
        assert_eq!(
            keys,
            vec!["count".to_string()],
            "CountRow 的序列化键必须是 PG 对 COUNT(*) 的投影名 count"
        );
    }

    /// from_row 读的列 == DTO 字段（按列名，不靠位置索引）。
    #[test]
    fn dto_contract_count_row_from_row_columns_match_fields() {
        // 只看实现部分：测试模块里的文档/断言也含 `row.get` 字面量。
        let dto = &DTO_SRC[..DTO_SRC.find("\n#[cfg(test)]").expect("找不到测试模块")];
        let from = &dto[dto.find("fn from_row").expect("找不到 CountRow::from_row")..];
        let mut cols = row_get_columns(from);
        cols.sort();
        cols.dedup();
        assert_eq!(
            cols,
            ["count"],
            "from_row 读的列必须与 CountRow 字段一一对应"
        );
    }

    /// NULL 语义逐字段：`COUNT(*)` 永不 NULL，legacy `row.get::<_, i64>(0)`
    /// 遇 NULL 会 panic。DTO 保持非 Option<i64>，不把 NULL 静默变成 0 或 null。
    #[test]
    fn dto_contract_count_row_null_semantics() {
        let v = serde_json::to_value(CountRow { count: 0 }).expect("CountRow 必须可序列化");
        assert_eq!(v, serde_json::json!({ "count": 0 }));
        assert!(
            v["count"].is_number(),
            "count 必须是 JSON number，不能是 null / 字符串"
        );
        let n = serde_json::to_value(CountRow {
            count: 2_147_483_648,
        })
        .expect("CountRow 必须可序列化");
        assert_eq!(
            n,
            serde_json::json!({ "count": 2_147_483_648i64 }),
            "count 必须是 i64 全量程（COUNT(*) 是 int8，不是 i32）"
        );
    }

    /// 同一形状复用 ≥3：有行来源的计数端点都必须走 CountRow，且不得再手写 count 键。
    ///
    /// 这是迁移前先写的 RED：旧实现这些 handler 全是手写 Map，本断言必失败。
    #[test]
    fn dto_contract_count_family_is_converged() {
        for (label, src, name) in FAMILY {
            let body = function_body(src, name);
            assert!(
                !body.contains(HAND_WRITTEN_COUNT_KEY),
                "{label}::{name} 仍有手写 count 响应键（CountRow 未覆盖该计数端点）"
            );
            assert!(body.contains("CountRow"), "{label}::{name} 未使用 CountRow");
        }
    }
}
