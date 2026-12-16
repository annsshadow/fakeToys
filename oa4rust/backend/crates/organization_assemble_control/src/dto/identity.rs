// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 身份行 DTO：`{id, name, unitId, identityId, creator, createTime}` 六键。
//!
//! `x_org_identity` / `x_org_duty` 的 23 个端点中有 22 个用完全相同的手写
//! `Map::from_iter` 映射这六个键；SELECT 恰好取 `id, name, unit_id, identity_id,
//! creator, create_time::text` 六列，投影已是最小集（无冗余列可收窄）。统一到
//! 本 DTO 后仅消除手写映射，键名与 NULL 语义仍与 legacy 逐列一致。
//!
//! NULL 语义严格复刻 legacy（不做归一）：`id`/`name` 用裸 `row.get`（NULL 会
//! panic，与旧代码一致），`unit_id`/`identity_id`/`creator`/`create_time` 用
//! `Option<String>` + `unwrap_or_default`（NULL → `""`）。
//!
//! 另 1 个函数 `identity_flag_mockdeletetoget` 对 unit_id/creator 也用裸
//! `row.get`（NULL 语义不同），保持手写并在 DTO_CONVERSION_NOTES.md 注明，不硬转。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 身份行。字段名保持 legacy 驼峰；可空文本列用 `String`，NULL 输出 `""`。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityRow {
    pub id: String,
    pub name: String,
    pub unit_id: String,
    pub identity_id: String,
    pub creator: String,
    pub create_time: String,
}

impl IdentityRow {
    /// 从一行六列（id, name, unit_id, identity_id, creator, create_time）构造 DTO。
    /// 逐列复刻 legacy 的 NULL 语义：id/name 裸 get，其余四列 NULL → `""`。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            name: row.get("name"),
            unit_id: row.get::<_, Option<String>>("unit_id").unwrap_or_default(),
            identity_id: row
                .get::<_, Option<String>>("identity_id")
                .unwrap_or_default(),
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

    use super::IdentityRow;

    const DTO_SRC: &str = include_str!("identity.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    // 22 个标准读法函数，全部序列化同一六键形状。
    const STANDARD: [&str; 22] = [
        "identity_list_like_mockputtopost",
        "identity_list_like_pinyin",
        "identity_list_like_pinyin_mockputtopost",
        "identity_list_pinyininitial",
        "identity_list_pinyininitial_mockputtopost",
        "identity_flag",
        "identity_flag_mockputtopost",
        "unitduty_flag",
        "unitduty_update_member",
        "unitduty_list_flag_prev_count",
        "unitduty_list_flag_next_count",
        "unitduty_list_unit_unitFlag",
        "unitduty_list_name_name",
        "unitduty_list_like",
        "unitduty_list_identity_identityFlag",
        "identity_list_flag_unitduty_name_unitDutyName",
        "identity_list_flag_prev_count",
        "identity_list_flag_next_count",
        "identity_list_unitduty_name_unitDutyName",
        "identity_list_unit_unitFlag",
        "identity_list_person_personFlag",
        "identity_list_like",
    ];

    /// 从 `fn from_row` 起到测试模块边界的源码片段（仅实现本身，不含测试断言里
    /// 的模拟 `row.get("...")` 字符串，避免列抽取把它们误认成 from_row 的列）。
    fn from_row_src() -> &'static str {
        let tail = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 IdentityRow::from_row")..];
        &tail[..tail.find("#[cfg(test)]").expect("找不到测试模块边界")]
    }

    /// serde 键必须与每个目标函数的主 SELECT 投影别名一一对应。
    /// 个别函数含 `unit_id IN (SELECT id ...)` 子查询，故只取含 identity_id 的
    /// 主投影核对，跳过子查询的单列 `SELECT id`。
    #[test]
    fn dto_contract_identity_row_fields_match_select() {
        let keys = serialized_keys(&IdentityRow::default());
        assert_eq!(
            keys,
            [
                "createTime",
                "creator",
                "id",
                "identityId",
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
                .find(|aliases| aliases.iter().any(|a| a == "identity_id"))
                .unwrap_or_else(|| panic!("{name}: 找不到含 identity_id 的六列主投影"));
            assert_fields_match_aliases(&keys, main, &[]);
        }
    }

    /// from_row 只能读这六个真实列，漏列会在运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_identity_row_from_row_columns_match_fields() {
        let cols = row_get_columns(from_row_src());
        assert_eq!(
            cols,
            [
                "create_time",
                "creator",
                "id",
                "identity_id",
                "name",
                "unit_id"
            ],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 逐列锁定 NULL 语义：id/name 保持裸 get（NULL→panic），其余四列 NULL→""。
    /// 这是「裸 get 保持裸 get，只有旧代码 NULL→"" 才用 unwrap_or_default」的
    /// 回归保护——任一列语义被改动（尤其 id/name 被误改成 Option）即变红。
    #[test]
    fn dto_contract_identity_row_null_semantics_per_field() {
        // rustfmt 会把 .get 链折行：去掉全部空白，使链式调用重新连成一行。
        let flat: String = from_row_src()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        // id/name：裸 get（NULL→panic），禁止被改成 Option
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
        // 其余四列：Option<String> + unwrap_or_default（NULL → ""）
        for col in ["unit_id", "identity_id", "creator", "create_time"] {
            let needle = format!("row.get::<_,Option<String>>(\"{col}\").unwrap_or_default()");
            assert!(
                flat.contains(&needle),
                "{col} 必须是 Option<String> + unwrap_or_default（NULL → \"\"）"
            );
        }
        // 默认序列化形状：所有 String 字段输出 ""，与旧代码 NULL→"" 一致。
        let v = serde_json::to_value(IdentityRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        for (k, val) in obj {
            assert_eq!(val, &serde_json::json!(""), "字段 {k} 的默认值必须是空串");
        }
    }
}
