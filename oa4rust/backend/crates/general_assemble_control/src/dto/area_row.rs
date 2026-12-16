// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 地区行的 9 键 DTO（id/name/parentId/level/province/city/district/creator/createTime）。
//! 对应 lib.rs 中 area_* 共 5 处同形状的手写 Map::from_iter 映射。
//! 列名 snake_case 与 SELECT 别名一致；serde rename 输出 camelCase JSON 键。
//! NULL 语义严格复刻旧代码：9 字段均为 NULL→""。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct AreaRow {
    pub id: String,
    pub name: String,
    #[serde(rename = "parentId")]
    pub parent_id: String,
    pub level: String,
    pub province: String,
    pub city: String,
    pub district: String,
    pub creator: String,
    #[serde(rename = "createTime")]
    pub create_time: String,
}

impl AreaRow {
    /// 从一行 9 列（见各 area_* handler 的 SELECT 投影）的 SELECT 结果构造 DTO。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            name: row.get::<_, Option<String>>("name").unwrap_or_default(),
            parent_id: row
                .get::<_, Option<String>>("parent_id")
                .unwrap_or_default(),
            level: row.get::<_, Option<String>>("level").unwrap_or_default(),
            province: row.get::<_, Option<String>>("province").unwrap_or_default(),
            city: row.get::<_, Option<String>>("city").unwrap_or_default(),
            district: row.get::<_, Option<String>>("district").unwrap_or_default(),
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

    const DTO_SRC: &str = include_str!("area_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 5] = [
        "area_list",
        "area_list_province_province",
        "area_list_province_province_city_city",
        "area_list_province_province_city_city_district_district",
        "area_get",
    ];

    /// 契约一：serde 键（camelCase）必须与每个目标函数的数据 SELECT 别名一一对应。
    #[test]
    fn dto_contract_area_fields_match_select() {
        let keys = serialized_keys(&AreaRow::default());
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            let data_proj = sets
                .iter()
                .find(|aliases| aliases.len() == 9)
                .unwrap_or_else(|| panic!("{name}: 找不到 9 列数据投影，实际 {sets:?}"));
            assert_fields_match_aliases(&keys, data_proj, &[]);
        }
    }

    /// 契约二：from_row 只能读这 9 个真实列，漏列会运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_area_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 AreaRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            [
                "city",
                "create_time",
                "creator",
                "district",
                "id",
                "level",
                "name",
                "parent_id",
                "province"
            ],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 契约三：逐字段 NULL 语义（9 字段 NULL→""）。
    #[test]
    fn dto_contract_area_null_semantics() {
        assert_legacy_null_semantics::<AreaRow>("AreaRow");
        let v = serde_json::to_value(AreaRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 9, "DTO 必须恰好 9 键");
        assert_eq!(
            &v,
            &serde_json::json!({
                "id": "", "name": "", "parentId": "", "level": "", "province": "",
                "city": "", "district": "", "creator": "", "createTime": "",
            }),
            "各字段 NULL 语义不符手写代码"
        );
    }
}
