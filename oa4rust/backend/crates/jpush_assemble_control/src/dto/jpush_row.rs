// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 推送配置行的 6 键 DTO（id/title/content/target/creator/createTime）。
//! 对应 lib.rs 中 list_jpushs / get_jpush / device_list_pushType 共 3 处同形状的手写
//! Map::from_iter 映射。列名 snake_case 与 SELECT 别名一致；serde rename 输出
//! camelCase JSON 键 createTime。
//! NULL 语义严格复刻旧代码：6 字段均为 NULL→""。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct JpushRow {
    pub id: String,
    pub title: String,
    pub content: String,
    pub target: String,
    pub creator: String,
    #[serde(rename = "createTime")]
    pub create_time: String,
}

impl JpushRow {
    /// 从一行 6 列（id, title, content, target, creator, create_time）的 SELECT 结果构造 DTO。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            title: row.get::<_, Option<String>>("title").unwrap_or_default(),
            content: row.get::<_, Option<String>>("content").unwrap_or_default(),
            target: row.get::<_, Option<String>>("target").unwrap_or_default(),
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
        assert_fields_match_aliases, assert_legacy_null_semantics, function_body, row_get_columns,
        select_aliases_all, serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("jpush_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 3] = ["list_jpushs", "get_jpush", "device_list_pushType"];

    /// 契约一：serde 键（camelCase）必须与每个目标函数的数据 SELECT 别名一一对应。
    #[test]
    fn dto_contract_jpush_fields_match_select() {
        let keys = serialized_keys(&JpushRow::default());
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            let data_proj = sets
                .iter()
                .find(|aliases| aliases.len() == 6)
                .unwrap_or_else(|| panic!("{name}: 找不到 6 列数据投影，实际 {sets:?}"));
            assert_fields_match_aliases(&keys, data_proj, &[]);
        }
    }

    /// 契约二：from_row 只能读这 6 个真实列，漏列会运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_jpush_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 JpushRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["content", "create_time", "creator", "id", "target", "title"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 契约三：逐字段 NULL 语义（6 字段 NULL→""）。
    #[test]
    fn dto_contract_jpush_null_semantics() {
        assert_legacy_null_semantics::<JpushRow>("JpushRow");
        let v = serde_json::to_value(JpushRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 6, "DTO 必须恰好 6 键");
        assert_eq!(
            &v,
            &serde_json::json!({
                "id": "", "title": "", "content": "", "target": "", "creator": "", "createTime": "",
            }),
            "各字段 NULL 语义不符手写代码"
        );
    }
}
