// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_org_person 的 5 键人员卡行 DTO（id/name/mobile/email/unitId）。
//!
//! 对应 lib.rs 的 personcard_listVCf_idList、personcard_listPersonalVCf_idList
//! 与 u2_org.rs 的 users_list 共 3 处同形状的 Map::from_iter 手写映射。
//!
//! 三处 SELECT 都是 `id, name, mobile, email, unit_id`（精确 5 列，全部被消费）。
//!
//! NULL 语义逐字段复刻手写代码：
//! - `id` / `name`：非 Option 的 String 读取（NULL 会 panic；两处是推断、一处显式
//!   `row.get::<_, String>`，运行时完全一致），DTO 统一成显式 `String`；
//! - `mobile` / `email` / `unit_id`：`Option<String>` + `unwrap_or_default()`，NULL → `""`。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrgPersonBriefRow {
    pub id: String,
    pub name: String,
    pub mobile: String,
    pub email: String,
    pub unit_id: String,
}

impl OrgPersonBriefRow {
    /// 从一行 5 列（id, name, mobile, email, unit_id）构造。
    pub fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, String>("id"),
            name: row.get::<_, String>("name"),
            mobile: row.get::<_, Option<String>>("mobile").unwrap_or_default(),
            email: row.get::<_, Option<String>>("email").unwrap_or_default(),
            unit_id: row.get::<_, Option<String>>("unit_id").unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, function_body, row_get_columns, select_aliases_all,
        serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("org_person_brief_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");
    const U2_ORG_SRC: &str = include_str!("../u2_org.rs");

    /// (源码, handler 名)。
    const FUNCS: [(&str, &str); 3] = [
        (LIB_SRC, "personcard_listVCf_idList"),
        (LIB_SRC, "personcard_listPersonalVCf_idList"),
        (U2_ORG_SRC, "users_list"),
    ];

    const ALIASES: [&str; 5] = ["email", "id", "mobile", "name", "unit_id"];

    fn target_projection(src: &str, name: &str) -> Vec<String> {
        let sets = select_aliases_all(function_body(src, name), "SELECT ", " FROM ");
        sets.iter()
            .find(|aliases| aliases.iter().any(|a| a == "unit_id"))
            .unwrap_or_else(|| panic!("{name}: 找不到含 unit_id 的数据投影，实际 {sets:?}"))
            .clone()
    }

    #[test]
    fn dto_contract_person_brief_fields_match_select() {
        let keys = serialized_keys(&OrgPersonBriefRow::default());
        assert_eq!(keys, ["email", "id", "mobile", "name", "unitId"]);
        for (src, name) in FUNCS {
            assert_fields_match_aliases(&keys, &target_projection(src, name), &[]);
        }
    }

    #[test]
    fn dto_contract_person_brief_projection_is_stable() {
        let mut expected: Vec<String> = ALIASES.iter().map(|s| s.to_string()).collect();
        expected.sort();
        for (src, name) in FUNCS {
            let mut actual = target_projection(src, name);
            actual.sort();
            assert_eq!(actual, expected, "{name}: 投影漂移");
        }
    }

    #[test]
    fn dto_contract_person_brief_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 OrgPersonBriefRow::from_row")..];
        assert_eq!(
            row_get_columns(from),
            ["email", "id", "mobile", "name", "unit_id"]
        );
    }

    #[test]
    fn dto_contract_person_brief_null_semantics() {
        assert_eq!(
            serde_json::to_value(OrgPersonBriefRow::default()).expect("可序列化"),
            serde_json::json!({"id": "", "name": "", "mobile": "", "email": "", "unitId": ""})
        );
        // 回归保护：id/name 必须保持非 Option（NULL panic），不得放宽为 Option。
        let from = &DTO_SRC[DTO_SRC.find("fn from_row").expect("找不到 from_row")..];
        assert!(from.contains("id: row.get::<_, String>(\"id\")"));
        assert!(from.contains("name: row.get::<_, String>(\"name\")"));
    }

    #[test]
    fn dto_contract_person_brief_handlers_use_dto() {
        let all = [LIB_SRC, U2_ORG_SRC].join("\n");
        assert_eq!(
            all.matches("OrgPersonBriefRow::from_row(").count(),
            FUNCS.len()
        );
        for (src, name) in FUNCS {
            assert_eq!(
                function_body(src, name)
                    .matches("OrgPersonBriefRow::from_row(")
                    .count(),
                1,
                "{name}: 必须恰好调用 1 次"
            );
        }
    }
}
