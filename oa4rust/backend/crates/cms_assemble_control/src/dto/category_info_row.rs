// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_cms_categoryinfo 的 7 键分类行 DTO
//! （id/name/parentId/appId/sortOrder/status/extContent）。
//! 对应 lib.rs 中 categoryinfo_alias_alias / categoryinfo_bind_categoryId_view_mockputtopost /
//! categoryinfo_id 共 3 处逐字相同的手写 Map::from_iter 映射。
//! 列名保持 snake_case 与 SELECT 别名一致；通过 serde rename 输出 camelCase JSON 键。
//!
//! 收益类型为「同形状复用 ≥3」：三处 SELECT 恰好投影 7 列且全部被消费
//! （无冗余列可收窄），但同一份 7 键形状被手抄三遍，其中 sort_order 的类型
//! （i32 → JSON number）与各列 NULL 语义靠人肉对齐。收敛后只有一处定义。
//!
//! NULL 语义与手写代码一致：id/name 裸 get（NULL panic），
//! parent_id/app_id/status/ext_content 为 NULL→""，sort_order 为 NULL→0。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct CategoryInfoRow {
    pub id: String,
    pub name: String,
    #[serde(rename = "parentId")]
    pub parent_id: String,
    #[serde(rename = "appId")]
    pub app_id: String,
    #[serde(rename = "sortOrder")]
    pub sort_order: i32,
    pub status: String,
    #[serde(rename = "extContent")]
    pub ext_content: String,
}

impl CategoryInfoRow {
    /// 从一行 7 列（id, name, parent_id, app_id, sort_order, status, ext_content）
    /// 的 SELECT 结果构造 DTO。
    pub fn from_row(row: &Row) -> Self {
        Self {
            // 主键与名称裸 get（推断 String），NULL 会 panic；保持与手写代码一致。
            id: row.get::<_, String>("id"),
            name: row.get::<_, String>("name"),
            parent_id: row
                .get::<_, Option<String>>("parent_id")
                .unwrap_or_default(),
            app_id: row.get::<_, Option<String>>("app_id").unwrap_or_default(),
            sort_order: row.get::<_, Option<i32>>("sort_order").unwrap_or(0),
            status: row.get::<_, Option<String>>("status").unwrap_or_default(),
            ext_content: row
                .get::<_, Option<String>>("ext_content")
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

    const DTO_SRC: &str = include_str!("category_info_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 3] = [
        "categoryinfo_alias_alias",
        "categoryinfo_bind_categoryId_view_mockputtopost",
        "categoryinfo_id",
    ];

    /// 精确的 7 列投影原文。
    /// 刻意不写成完整 SELECT 字面量，避免被字段清单的 self-test 误选为注入点。
    const PROJECTION_COLS: &str = "id, name, parent_id, app_id, sort_order, status, ext_content";

    /// 归一化后应与 DTO 序列化键一一对应的 SELECT 别名。
    const ALIASES: [&str; 7] = [
        "app_id",
        "ext_content",
        "id",
        "name",
        "parent_id",
        "sort_order",
        "status",
    ];

    /// serde 键（camelCase）必须与每个目标函数含目标行的 SELECT 投影一一对应。
    #[test]
    fn dto_contract_category_info_fields_match_select() {
        let keys = serialized_keys(&CategoryInfoRow::default());
        assert_eq!(
            keys,
            [
                "appId",
                "extContent",
                "id",
                "name",
                "parentId",
                "sortOrder",
                "status"
            ],
            "DTO 序列化键必须与 legacy JSON 键一致"
        );
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let projection = format!("SELECT {PROJECTION_COLS} FROM ");
            assert!(
                body.contains(&projection),
                "{name}: 必须存在精确的 7 列投影 {projection:?}"
            );
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            let target = sets
                .iter()
                .find(|aliases| aliases.iter().any(|a| a == "sort_order"))
                .unwrap_or_else(|| panic!("{name}: 找不到 7 列目标 SELECT 投影，实际 = {sets:?}"));
            assert_fields_match_aliases(&keys, target, &[]);
        }
    }

    /// 投影已是最小集：恰好是 DTO 消费的 7 列，多一列（未被消费）或丢一列都变红。
    ///
    /// 本族没有可删的冗余列（收益是复用而不是收窄），本断言钉住「不许再加宽」。
    #[test]
    fn dto_contract_category_info_projection_is_minimal() {
        for name in FUNCS {
            let sets = select_aliases_all(function_body(LIB_SRC, name), "SELECT ", " FROM ");
            let target = sets
                .iter()
                .find(|aliases| aliases.iter().any(|a| a == "sort_order"))
                .unwrap_or_else(|| panic!("{name}: 找不到 7 列目标 SELECT 投影，实际 = {sets:?}"));
            let mut actual = target.clone();
            actual.sort();
            assert_eq!(
                actual, ALIASES,
                "{name}: SELECT 投影必须恰好是被消费的 7 列，不得多也不得少"
            );
        }
    }

    /// from_row 只能读这 7 个真实列，漏列会运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_category_info_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 CategoryInfoRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            [
                "app_id",
                "ext_content",
                "id",
                "name",
                "parent_id",
                "sort_order",
                "status"
            ],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
        assert_eq!(ALIASES.len(), cols.len(), "目标列数必须一致");
    }

    /// 逐字段 NULL 语义：id/name 裸 get 会 panic（不可用 Default 覆盖），
    /// 其余文本列 NULL→""，sort_order NULL→0。
    #[test]
    fn dto_contract_category_info_null_semantics() {
        let v = serde_json::to_value(CategoryInfoRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 7, "DTO 必须恰好 7 键");
        let expected = serde_json::json!({
            "id": "",
            "name": "",
            "parentId": "",
            "appId": "",
            "sortOrder": 0,
            "status": "",
            "extContent": "",
        });
        assert_eq!(&v, &expected, "各字段 NULL 语义不符手写代码");
        // 回归保护：id/name 必须是裸 get::<String>，不得回退为 Option（NULL→null）。
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 CategoryInfoRow::from_row")..];
        assert!(
            from.contains("id: row.get::<_, String>(\"id\")"),
            "id 必须保持裸 get（NULL panic），不得放宽为 Option"
        );
        assert!(
            from.contains("name: row.get::<_, String>(\"name\")"),
            "name 必须保持裸 get（NULL panic），不得放宽为 Option"
        );
        assert!(
            from.contains("row.get::<_, Option<i32>>(\"sort_order\").unwrap_or(0)"),
            "sort_order 必须保持 Option<i32> + unwrap_or(0)"
        );
    }

    /// 每个目标 handler 都必须经由 CategoryInfoRow 输出，不再保留手写 camelCase 映射。
    #[test]
    fn dto_contract_category_info_handlers_use_dto() {
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let used = body.matches("CategoryInfoRow::from_row(").count();
            assert_eq!(
                used, 1,
                "{name}: 目标 handler 必须恰好调用 1 次 CategoryInfoRow::from_row"
            );
            for key in [
                "\"parentId\".to_string()",
                "\"sortOrder\".to_string()",
                "\"extContent\".to_string()",
            ] {
                assert!(
                    !body.contains(key),
                    "{name}: 仍残留手写 camelCase 行映射（{key}）"
                );
            }
        }
    }
}
