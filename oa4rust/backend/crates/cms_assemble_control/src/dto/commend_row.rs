// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_cms_commend / x_cms_comment 的 4 键行 DTO
//! （id/docId/personId/createTime）。
//! 对应 lib.rs 中 commend_id / comment_id_commend / review_v2_search /
//! commend_list_paging 共 4 处同形状的 Map::from_iter 手写映射。
//! 列名保持 snake_case 与 SELECT 别名一致；通过 serde rename 输出 camelCase JSON 键。
//! NULL 语义与手写代码一致：id/doc_id 裸 get（NULL panic），
//! person_id/create_time 为 NULL→""。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct CommendRow {
    pub id: String,
    #[serde(rename = "docId")]
    pub doc_id: String,
    #[serde(rename = "personId")]
    pub person_id: String,
    #[serde(rename = "createTime")]
    pub create_time: String,
}

impl CommendRow {
    /// 从一行 4 列（id, doc_id, person_id, create_time）的 SELECT 结果构造 DTO。
    pub fn from_row(row: &Row) -> Self {
        Self {
            // 主键与外键裸 get（推断 String），NULL 会 panic；保持与手写代码一致。
            id: row.get::<_, String>("id"),
            doc_id: row.get::<_, String>("doc_id"),
            person_id: row
                .get::<_, Option<String>>("person_id")
                .unwrap_or_default(),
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

    use super::*;

    const DTO_SRC: &str = include_str!("commend_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 4] = [
        "commend_id",
        "comment_id_commend",
        "review_v2_search",
        "commend_list_paging",
    ];

    /// 精确的 4 列投影原文（create_time 经 ::text 转文本）。
    /// 刻意不写成完整 SELECT 字面量，避免被字段清单的 self-test 误选为注入点。
    const PROJECTION_COLS: &str = "id, doc_id, person_id, create_time::text";

    /// 归一化后应与 DTO 序列化键一一对应的 SELECT 别名。
    const ALIASES: [&str; 4] = ["id", "doc_id", "person_id", "create_time"];

    /// serde 键（camelCase）必须与每个目标函数含目标行的 SELECT 投影一一对应。
    /// commend_list_paging 另有一个 COUNT(*) 投影，须按含 doc_id 的那一段挑选。
    #[test]
    fn dto_contract_commend_row_fields_match_select() {
        let keys = serialized_keys(&CommendRow::default());
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let projection = format!("SELECT {PROJECTION_COLS} FROM ");
            assert!(
                body.contains(&projection),
                "{name}: 必须存在精确的 4 列投影 {projection:?}"
            );
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            let target = sets
                .iter()
                .find(|aliases| {
                    aliases.len() == ALIASES.len() && aliases.iter().any(|a| a == "create_time")
                })
                .unwrap_or_else(|| panic!("{name}: 找不到 4 列目标 SELECT 投影，实际 = {sets:?}"));
            assert_fields_match_aliases(&keys, target, &[]);
        }
    }

    /// from_row 只能读这 4 个真实列，漏列会运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_commend_row_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 CommendRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["create_time", "doc_id", "id", "person_id"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
        assert_eq!(ALIASES.len(), cols.len(), "目标列数必须一致");
        let mut expected = ALIASES.to_vec();
        expected.sort();
        assert_eq!(cols, expected, "from_row 列集合必须等于目标 SELECT 投影");
    }

    /// 逐字段 NULL 语义：id/doc_id 裸 get 会 panic（不可用 Default 覆盖），
    /// person_id/create_time 为 NULL→""。
    #[test]
    fn dto_contract_commend_row_null_semantics() {
        let v = serde_json::to_value(CommendRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 4, "DTO 必须恰好 4 键");
        let expected = serde_json::json!({
            "id": "",
            "docId": "",
            "personId": "",
            "createTime": "",
        });
        assert_eq!(&v, &expected, "各字段 NULL 语义不符手写代码");
        // 回归保护：id/doc_id 必须是裸 get::<String>，不得回退为 Option（NULL→null）。
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 CommendRow::from_row")..];
        assert!(
            from.contains("id: row.get::<_, String>(\"id\")"),
            "id 必须保持裸 get（NULL panic），不得放宽为 Option"
        );
        assert!(
            from.contains("doc_id: row.get::<_, String>(\"doc_id\")"),
            "doc_id 必须保持裸 get（NULL panic），不得放宽为 Option"
        );
    }

    /// 每个目标 handler 都必须经由 CommendRow 输出，不再保留手写 camelCase 映射。
    #[test]
    fn dto_contract_commend_row_handlers_use_dto() {
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let used = body.matches("CommendRow::from_row(").count();
            assert_eq!(
                used, 1,
                "{name}: 目标 handler 必须恰好调用 1 次 CommendRow::from_row"
            );
            assert!(
                !body.contains("\"docId\".to_string()"),
                "{name}: 仍残留手写 camelCase 行映射"
            );
            assert!(
                !body.contains("\"createTime\".to_string()"),
                "{name}: 仍残留手写 camelCase 行映射"
            );
        }
    }
}
