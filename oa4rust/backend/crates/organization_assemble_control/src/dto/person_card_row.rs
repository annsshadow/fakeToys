// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 人员卡行 DTO：`{id, name, mobile, email, unitId, creator, createTime}` 七键。
//!
//! `x_org_person` 的 11 个端点中有 10 个用完全相同的手写 `Map::from_iter`
//! 映射这七个键；SELECT 恰好取 `id, name, mobile, email, unit_id, creator,
//! create_time::text` 七列，投影已是最小集（无冗余列可收窄）。统一到本 DTO
//! 后仅消除手写映射，键名与 NULL 语义仍与 legacy 逐列一致。
//!
//! NULL 语义严格复刻 legacy（不做归一）：`id`/`name` 用裸 `row.get`（NULL 会
//! panic，与旧代码一致），其余五列用 `Option<String>` + `unwrap_or_default`
//! （NULL → `""`）。
//!
//! 另 1 个函数 `personcard_flag_mockdeletetoget` 对 mobile/email/unitId/creator
//! 也用裸 `row.get`（NULL 语义不同），保持手写并在 DTO_CONVERSION_NOTES.md
//! 注明，不硬转。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 人员卡行。字段名保持 legacy 驼峰；可空文本列用 `String`，NULL 输出 `""`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonCardRow {
    pub id: String,
    pub name: String,
    pub mobile: String,
    pub email: String,
    pub unit_id: String,
    pub creator: String,
    pub create_time: String,
}

impl PersonCardRow {
    /// 从一行七列（id, name, mobile, email, unit_id, creator, create_time）构造 DTO。
    /// 逐列复刻 legacy 的 NULL 语义：id/name 裸 get，其余五列 NULL → `""`。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            name: row.get("name"),
            mobile: row.get::<_, Option<String>>("mobile").unwrap_or_default(),
            email: row.get::<_, Option<String>>("email").unwrap_or_default(),
            unit_id: row.get::<_, Option<String>>("unit_id").unwrap_or_default(),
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

    use super::PersonCardRow;

    const DTO_SRC: &str = include_str!("person_card_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    // 10 个标准读法函数，全部序列化同一七键形状。
    // `personcard_flag_mockdeletetoget` 的 NULL 语义不同，不在此列。
    const STANDARD: [&str; 10] = [
        "organization_assemble_control_person_list_like",
        "personcard_listgrouptypes",
        "personcard_listpaging_page_page_size_size_mockputtopost",
        "personcard_listpagingwithgroup_page_page_size_size_mockputtopost",
        "personcard_mylist",
        "personcard_flag",
        "personcard_listpagingwithgroup_page_page_size_size",
        "personcard_listpaging_page_page_size_size",
        "personcard_createQR_cardId",
        "personcard_createCode_cardId",
    ];

    /// 从 `fn from_row` 起到测试模块边界的源码片段（仅实现本身，不含测试断言里
    /// 的模拟 `row.get("...")` 字符串，避免列抽取把它们误认成 from_row 的列）。
    fn from_row_src() -> &'static str {
        let tail = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 PersonCardRow::from_row")..];
        &tail[..tail.find("#[cfg(test)]").expect("找不到测试模块边界")]
    }

    /// serde 键必须与每个目标函数的主 SELECT 投影别名一一对应。
    #[test]
    fn dto_contract_person_card_row_fields_match_select() {
        let keys = serialized_keys(&PersonCardRow::default());
        assert_eq!(
            keys,
            [
                "createTime",
                "creator",
                "email",
                "id",
                "mobile",
                "name",
                "unitId"
            ],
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
                .find(|aliases| aliases.iter().any(|a| a == "mobile"))
                .unwrap_or_else(|| panic!("{name}: 找不到含 mobile 的七列主投影"));
            assert_fields_match_aliases(&keys, main, &[]);
        }
    }

    /// from_row 只能读这七个真实列，漏列会在运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_person_card_row_from_row_columns_match_fields() {
        let cols = row_get_columns(from_row_src());
        assert_eq!(
            cols,
            [
                "create_time",
                "creator",
                "email",
                "id",
                "mobile",
                "name",
                "unit_id"
            ],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 逐列锁定 NULL 语义：id/name 保持裸 get（NULL→panic），其余五列 NULL→""。
    #[test]
    fn dto_contract_person_card_row_null_semantics_per_field() {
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
        for col in ["mobile", "email", "unit_id", "creator", "create_time"] {
            let needle = format!("row.get::<_,Option<String>>(\"{col}\").unwrap_or_default()");
            assert!(
                flat.contains(&needle),
                "{col} 必须是 Option<String> + unwrap_or_default（NULL → \"\"）"
            );
        }
        let v = serde_json::to_value(PersonCardRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        for (k, val) in obj {
            assert_eq!(val, &serde_json::json!(""), "字段 {k} 的默认值必须是空串");
        }
    }

    /// 边界守卫：10 处标准读法已用 DTO，NULL 语义不同的
    /// `personcard_flag_mockdeletetoget` 必须仍保留手写，防止被误转而改变行为。
    #[test]
    fn dto_contract_person_card_row_exception_stays_handwritten() {
        let calls = LIB_SRC.matches("PersonCardRow::from_row(").count();
        assert_eq!(
            calls, 10,
            "只有 10 个标准函数可套用 PersonCardRow，异常函数必须保持手写"
        );
        let body = function_body(LIB_SRC, "personcard_flag_mockdeletetoget");
        assert!(
            body.contains("Map::from_iter"),
            "NULL 语义不同的 mockdeletetoget 必须保留手写 Map::from_iter"
        );
        assert!(
            !body.contains("PersonCardRow"),
            "NULL 语义不同的 mockdeletetoget 不得套用 PersonCardRow"
        );
    }
}
