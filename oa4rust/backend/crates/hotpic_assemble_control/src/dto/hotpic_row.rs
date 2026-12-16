// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_hotpic 的五键 DTO：{id, title, imageUrl, creator, createTime}。
//!
//! SELECT 列为 `id, title, image_url, creator, create_time::text AS create_time`。
//!
//! NULL 语义严格复刻旧手写映射（见 migrations/029、033）：
//! - id / title：schema NOT NULL，裸 `row.get`，NULL 由数据库保证不发生；
//! - image_url：`Option<String> → unwrap_or_default()`，NULL→""；
//! - creator / create_time：可空列（create_time TIMESTAMP、creator 为后加 TEXT），
//!   旧代码 `row.get::<Option<String>>().into()` 保留 Option→null，DTO 用
//!   `Option<String>` + derive Serialize 得到同样的 null 语义。
//! - `create_time::text AS create_time` 的 cast 由 SQL 负责，DTO 只读文本别名。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct HotpicRow {
    pub id: String,
    pub title: String,
    #[serde(rename = "imageUrl")]
    pub image_url: String,
    pub creator: Option<String>,
    #[serde(rename = "createTime")]
    pub create_time: Option<String>,
}

impl HotpicRow {
    /// 从一行 5 列（id, title, image_url, creator, create_time）的 SELECT 结果构造 DTO。
    pub fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            title: row.get("title"),
            image_url: row
                .get::<_, Option<String>>("image_url")
                .unwrap_or_default(),
            creator: row.get::<_, Option<String>>("creator"),
            create_time: row.get::<_, Option<String>>("create_time"),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{row_get_columns, serialized_keys};

    use super::*;

    const DTO_SRC: &str = include_str!("hotpic_row.rs");

    #[test]
    fn dto_contract_hotpic_keys_match_wire_fields() {
        let mut keys = serialized_keys(&HotpicRow::default());
        keys.sort();
        assert_eq!(keys, ["createTime", "creator", "id", "imageUrl", "title"]);
    }

    #[test]
    fn dto_contract_hotpic_from_row_columns_match_select() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 HotpicRow::from_row")..];
        let cols = row_get_columns(from);
        // SELECT: id, title, image_url, creator, create_time::text AS create_time
        assert_eq!(cols, ["create_time", "creator", "id", "image_url", "title"]);
    }

    #[test]
    fn dto_contract_hotpic_null_semantics() {
        let v = serde_json::to_value(HotpicRow::default()).expect("DTO 必须可序列化");
        let expected = serde_json::json!({
            "id": "", "title": "", "imageUrl": "", "creator": null, "createTime": null,
        });
        assert_eq!(v, expected);
    }
}
