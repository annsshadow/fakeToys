// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 导入结果行 DTO：`{id, personId, status, message, createTime}` 五键。
//!
//! `x_org_import_result` 的 3 个读取端点（`inputperson_template`、
//! `inputperson_wipe`、`inputperson_result_flag_flag`）用完全相同的手写
//! `Map::from_iter` 映射这五个键；SELECT 恰好取 `id, person_id, status,
//! message, create_time::text` 五列，投影已是最小集（无冗余列可收窄）。
//! 3 处 NULL 语义逐列一致，全部可无损收敛，无保留项。
//!
//! NULL 语义严格复刻 legacy（不做归一）：`id` 用裸 `row.get`（NULL 会
//! panic，与旧代码一致），其余四列用 `Option<String>` + `unwrap_or_default`
//! （NULL → `""`）。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 导入结果行。字段名保持 legacy 驼峰；可空文本列用 `String`，NULL 输出 `""`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResultRow {
    pub id: String,
    pub person_id: String,
    pub status: String,
    pub message: String,
    pub create_time: String,
}

impl ImportResultRow {
    /// 从一行五列（id, person_id, status, message, create_time）构造 DTO。
    /// 逐列复刻 legacy 的 NULL 语义：id 裸 get，其余四列 NULL → `""`。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            person_id: row
                .get::<_, Option<String>>("person_id")
                .unwrap_or_default(),
            status: row.get::<_, Option<String>>("status").unwrap_or_default(),
            message: row.get::<_, Option<String>>("message").unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("create_time")
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, function_body, row_get_columns, select_aliases_all,
        serialized_keys,
    };

    use super::ImportResultRow;

    const DTO_SRC: &str = include_str!("import_result_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    // 3 个读取 x_org_import_result 的端点，全部序列化同一五键形状。
    const STANDARD: [&str; 3] = [
        "inputperson_template",
        "inputperson_wipe",
        "inputperson_result_flag_flag",
    ];

    /// 从 `fn from_row` 起到测试模块边界的源码片段（仅实现本身，不含测试断言里
    /// 的模拟 `row.get("...")` 字符串，避免列抽取把它们误认成 from_row 的列）。
    fn from_row_src() -> &'static str {
        let tail = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 ImportResultRow::from_row")..];
        &tail[..tail.find("#[cfg(test)]").expect("找不到测试模块边界")]
    }

    /// serde 键必须与每个目标函数的主 SELECT 投影别名一一对应。
    #[test]
    fn dto_contract_import_result_row_fields_match_select() {
        let keys = serialized_keys(&ImportResultRow::default());
        assert_eq!(
            keys,
            ["createTime", "id", "message", "personId", "status"],
            "DTO 序列化键必须与 legacy JSON 键一致"
        );
        for name in STANDARD.iter() {
            let body = function_body(LIB_SRC, name);
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            assert!(!sets.is_empty(), "{name}: 未找到 SELECT 投影");
            let main = sets
                .iter()
                .find(|aliases| aliases.iter().any(|a| a == "person_id"))
                .unwrap_or_else(|| panic!("{name}: 找不到含 person_id 的五列主投影"));
            assert_fields_match_aliases(&keys, main, &[]);
        }
    }

    /// from_row 只能读这五个真实列，漏列会在运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_import_result_row_from_row_columns_match_fields() {
        let cols = row_get_columns(from_row_src());
        assert_eq!(
            cols,
            ["create_time", "id", "message", "person_id", "status"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 逐列锁定 NULL 语义：id 保持裸 get（NULL→panic），其余四列 NULL→""。
    #[test]
    fn dto_contract_import_result_row_null_semantics_per_field() {
        // rustfmt 会把 .get 链折行：去掉全部空白，使链式调用重新连成一行。
        let flat: String = from_row_src()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        assert!(flat.contains("id:row.get(\"id\")"), "id 必须保持裸 get");
        assert!(
            !flat.contains("Option<String>>(\"id\")"),
            "id 不得改成 Option（会改变 NULL 语义）"
        );
        for col in ["person_id", "status", "message", "create_time"] {
            let needle = format!("row.get::<_,Option<String>>(\"{col}\").unwrap_or_default()");
            assert!(
                flat.contains(&needle),
                "{col} 必须是 Option<String> + unwrap_or_default（NULL → \"\"）"
            );
        }
        let v = serde_json::to_value(ImportResultRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        for (k, val) in obj {
            assert_eq!(val, &serde_json::json!(""), "字段 {k} 的默认值必须是空串");
        }
    }

    /// 边界守卫：该行形状恰好只有 3 处手写映射，收敛后不得再有落单的手写块。
    #[test]
    fn dto_contract_import_result_row_covers_whole_family() {
        let calls = LIB_SRC.matches("ImportResultRow::from_row(").count();
        assert_eq!(calls, 3, "x_org_import_result 的五键族应恰好 3 处");
    }
}
