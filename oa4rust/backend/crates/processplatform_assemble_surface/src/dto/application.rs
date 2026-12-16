// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `application_list` 的强类型行 DTO。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// `application_list` 返回的一行（来自 `PP_E_APPLICATION`）。
///
/// 与 legacy 手写 `Map::from_iter` 逐字段等价：
/// - `id` / `createTime` / `updateTime` 用 `String`，NULL → `""`（`unwrap_or_default`）；
/// - `name` / `icon` / `category` 用 `Option<String>`，NULL → JSON `null`
///   （legacy `map(Value::String).unwrap_or(Value::Null)`）。
///
/// 注意 `category` 的来源是列 `xapplicationCategory`，列名与 JSON 键不同名，
/// 这是 legacy 契约，不要"对齐"列名去改 JSON 键。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationRow {
    pub id: String,
    pub name: Option<String>,
    pub icon: Option<String>,
    pub category: Option<String>,
    pub create_time: String,
    pub update_time: String,
}

impl ApplicationRow {
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("xid").unwrap_or_default(),
            name: row.get("xname"),
            icon: row.get("xicon"),
            category: row.get("xapplicationCategory"),
            create_time: row
                .get::<_, Option<String>>("xcreateTime")
                .unwrap_or_default(),
            update_time: row
                .get::<_, Option<String>>("xupdateTime")
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{function_body, select_aliases, serialized_keys};

    use super::ApplicationRow;

    // application_list 的 SELECT 投影有 13 列，但 legacy 只序列化 6 键；
    // 多出的 7 列从未出现在响应里，DTO 必须精确复刻这 6 键（顺序无关）。
    #[test]
    fn dto_contract_application_row_keys_match_legacy() {
        let mut keys = serialized_keys(&ApplicationRow::default());
        keys.sort();
        assert_eq!(
            keys,
            vec![
                "category".to_string(),
                "createTime".to_string(),
                "icon".to_string(),
                "id".to_string(),
                "name".to_string(),
                "updateTime".to_string(),
            ],
            "DTO 序列化键必须与 application_list 的 legacy 6 键一致"
        );
    }

    // from_row 读的每一列都必须在本 handler 的 SELECT 投影里，否则运行时 row.get panic。
    #[test]
    fn dto_contract_application_row_columns_in_select() {
        let src = include_str!("../application.rs");
        let aliases = select_aliases(
            function_body(src, "application_list"),
            "SELECT ",
            " FROM PP_E_APPLICATION WHERE 1=1",
        );
        for col in [
            "xid",
            "xname",
            "xicon",
            "xapplicationCategory",
            "xcreateTime",
            "xupdateTime",
        ] {
            assert!(
                aliases.iter().any(|a| a == col),
                "application_list 的 SELECT 投影缺少 DTO 来源列 {col}；投影 = {aliases:?}"
            );
        }
    }

    // legacy 的 NULL 语义逐字段复刻：id/时间戳是空串，name/icon/category 是 null。
    #[test]
    fn dto_contract_application_row_null_semantics() {
        let v = serde_json::to_value(ApplicationRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须是 JSON 对象");
        assert_eq!(obj.len(), 6, "字段数必须与 legacy 6 键一致");
        for k in ["id", "createTime", "updateTime"] {
            assert_eq!(
                obj[k],
                serde_json::json!(""),
                "字段 {k:?} 的 NULL 必须是空串（legacy unwrap_or_default）"
            );
        }
        for k in ["name", "icon", "category"] {
            assert_eq!(
                obj[k],
                serde_json::json!(null),
                "字段 {k:?} 的 NULL 必须是 null（legacy unwrap_or(Value::Null)）"
            );
        }
    }

    // 非空值：JSON 键保持 legacy 驼峰，Option 字段正确输出字符串。
    #[test]
    fn dto_contract_application_row_values_are_unchanged() {
        let row = ApplicationRow {
            id: "a-1".into(),
            name: Some("OA".into()),
            icon: Some("i".into()),
            category: Some("c".into()),
            create_time: "2026-01-01".into(),
            update_time: "2026-01-02".into(),
        };
        let v = serde_json::to_value(row).expect("DTO 必须可序列化");
        assert_eq!(v["id"], "a-1");
        assert_eq!(v["name"], "OA");
        assert_eq!(v["icon"], "i");
        assert_eq!(v["category"], "c");
        assert_eq!(v["createTime"], "2026-01-01");
        assert_eq!(v["updateTime"], "2026-01-02");
    }
}
