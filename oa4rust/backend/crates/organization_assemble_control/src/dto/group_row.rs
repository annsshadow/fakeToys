// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 组行 DTO：`{id, name, unitId, type, creator, createTime}` 六键。
//!
//! `x_org_group` 的 18 个端点中有 12 个用完全相同的手写 `Map::from_iter`
//! 映射这六个键；SELECT 恰好取 `id, name, unit_id, type, creator,
//! create_time::text` 六列，投影已是最小集（无冗余列可收窄）。统一到本 DTO
//! 后仅消除手写映射，键名与 NULL 语义仍与 legacy 逐列一致。
//!
//! NULL 语义严格复刻 legacy（不做归一）：`id`/`name` 用裸 `row.get`（NULL 会
//! panic，与旧代码一致），其余四列用 `Option<String>` + `unwrap_or_default`
//! （NULL → `""`）。
//!
//! 另 6 个函数 NULL 语义不同，保持手写并在 DTO_CONVERSION_NOTES.md 注明，
//! 不硬转：5 个全 OPT（id/name 也 `Option`+`unwrap_or_default`，NULL → `""`），
//! 1 个 `group_flag_mockdeletetoget` 的 unit_id/type/creator 用裸 `row.get`
//! （NULL → panic）。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 组行。字段名保持 legacy 驼峰；可空文本列用 `String`，NULL 输出 `""`。
/// `type` 是 Rust 关键字，故 Rust 字段名为 `group_type`，serde 键仍是 `type`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupRow {
    pub id: String,
    pub name: String,
    pub unit_id: String,
    #[serde(rename = "type")]
    pub group_type: String,
    pub creator: String,
    pub create_time: String,
}

impl GroupRow {
    /// 从一行六列（id, name, unit_id, type, creator, create_time）构造 DTO。
    /// 逐列复刻 legacy 的 NULL 语义：id/name 裸 get，其余四列 NULL → `""`。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            name: row.get("name"),
            unit_id: row.get::<_, Option<String>>("unit_id").unwrap_or_default(),
            group_type: row.get::<_, Option<String>>("type").unwrap_or_default(),
            creator: row.get::<_, Option<String>>("creator").unwrap_or_default(),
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

    use super::GroupRow;

    const DTO_SRC: &str = include_str!("group_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    // 12 个标准读法函数，全部序列化同一六键形状。
    // 另 6 个函数 NULL 语义不同，不在此列（见 EXCEPTIONS）。
    const STANDARD: [&str; 12] = [
        "group_list_like_mockputtopost",
        "group_list_like_pinyin",
        "group_list_like_pinyin_mockputtopost",
        "group_list_pinyininitial",
        "group_list_pinyininitial_mockputtopost",
        "group_list_flag_sub_direct",
        "group_list_flag_sup_direct",
        "group_flag",
        "group_flag_mockputtopost",
        "group_list_flag_prev_count",
        "group_list_flag_next_count",
        "group_list_like",
    ];

    // NULL 语义不同、保持手写的 6 个函数。
    const EXCEPTIONS: [&str; 6] = [
        "group_list_flag_sub_nested",
        "group_list_flag_sup_nested",
        "group_flag_mockdeletetoget",
        "group_list_role_roleFlag",
        "group_list_person_personFlag_sup_nested",
        "group_list_person_personFlag_sup_direct",
    ];

    /// 从 `fn from_row` 起到测试模块边界的源码片段（仅实现本身，不含测试断言里
    /// 的模拟 `row.get("...")` 字符串，避免列抽取把它们误认成 from_row 的列）。
    fn from_row_src() -> &'static str {
        let tail = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 GroupRow::from_row")..];
        &tail[..tail.find("#[cfg(test)]").expect("找不到测试模块边界")]
    }

    /// serde 键必须与每个目标函数的主 SELECT 投影别名一一对应。
    #[test]
    fn dto_contract_group_row_fields_match_select() {
        let keys = serialized_keys(&GroupRow::default());
        assert_eq!(
            keys,
            ["createTime", "creator", "id", "name", "type", "unitId"],
            "DTO 序列化键必须与 legacy JSON 键一致"
        );
        for name in STANDARD.iter() {
            // format! 里的 SQL 用 `\` 续行：去掉续行符，避免它成为最后一列别名的
            // 尾 token（否则 create_time::text \ 会被解析成空别名）。
            let body = function_body(LIB_SRC, name).replace("\\\n", " ");
            let sets = select_aliases_all(&body, "SELECT ", " FROM ");
            assert!(!sets.is_empty(), "{name}: 未找到 SELECT 投影");
            let main = sets
                .iter()
                .find(|aliases| aliases.iter().any(|a| a == "unit_id"))
                .unwrap_or_else(|| panic!("{name}: 找不到含 unit_id 的六列主投影"));
            assert_fields_match_aliases(&keys, main, &[]);
        }
    }

    /// from_row 只能读这六个真实列，漏列会在运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_group_row_from_row_columns_match_fields() {
        let cols = row_get_columns(from_row_src());
        assert_eq!(
            cols,
            ["create_time", "creator", "id", "name", "type", "unit_id"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 逐列锁定 NULL 语义：id/name 保持裸 get（NULL→panic），其余四列 NULL→""。
    #[test]
    fn dto_contract_group_row_null_semantics_per_field() {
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
        assert!(
            flat.contains("name:row.get(\"name\")"),
            "name 必须保持裸 get"
        );
        assert!(
            !flat.contains("Option<String>>(\"name\")"),
            "name 不得改成 Option（会改变 NULL 语义）"
        );
        for col in ["unit_id", "type", "creator", "create_time"] {
            let needle = format!("row.get::<_,Option<String>>(\"{col}\").unwrap_or_default()");
            assert!(
                flat.contains(&needle),
                "{col} 必须是 Option<String> + unwrap_or_default（NULL → \"\"）"
            );
        }
        let v = serde_json::to_value(GroupRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        for (k, val) in obj {
            assert_eq!(val, &serde_json::json!(""), "字段 {k} 的默认值必须是空串");
        }
    }

    /// 边界守卫：12 处标准读法已用 DTO，NULL 语义不同的 6 个函数必须仍保留手写。
    #[test]
    fn dto_contract_group_row_exceptions_stay_handwritten() {
        let calls = LIB_SRC.matches("GroupRow::from_row(").count();
        assert_eq!(
            calls, 12,
            "只有 12 个标准函数可套用 GroupRow，异常函数必须保持手写"
        );
        for name in EXCEPTIONS.iter() {
            let body = function_body(LIB_SRC, name);
            assert!(
                body.contains("Map::from_iter"),
                "NULL 语义不同的 {name} 必须保留手写 Map::from_iter"
            );
            assert!(
                !body.contains("GroupRow"),
                "NULL 语义不同的 {name} 不得套用 GroupRow"
            );
        }
    }
}
