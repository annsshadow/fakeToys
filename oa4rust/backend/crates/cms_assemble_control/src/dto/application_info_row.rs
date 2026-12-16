// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_cms_appinfo 的 6 键行 DTO（id/alias/appType/icon/enabled/manager）。
//! 对应 lib.rs 中 application_id / appinfo_alias_alias / appinfo_get_user_publish_appId /
//! appinfo_appId_icon_size_size / appinfo_id 共 5 处同形状的 Map::from_iter 手写映射。
//! 列名保持 snake_case 与 SELECT 别名一致；通过 serde rename 输出 camelCase JSON 键。
//! NULL 语义与手写代码一致：id/app_type 裸 get（NULL panic），
//! alias/icon/manager 为 NULL→""，enabled 为 NULL→false。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct AppInfoRow {
    pub id: String,
    pub alias: String,
    #[serde(rename = "appType")]
    pub app_type: String,
    pub icon: String,
    pub enabled: bool,
    pub manager: String,
}

impl AppInfoRow {
    /// 从一行 6 列（id, alias, app_type, icon, enabled, manager）的 SELECT 结果构造 DTO。
    pub fn from_row(row: &Row) -> Self {
        Self {
            // 主键裸 get（推断 String），NULL 会 panic；保持与手写代码一致，不放宽为 Option。
            id: row.get::<_, String>("id"),
            alias: row.get::<_, Option<String>>("alias").unwrap_or_default(),
            app_type: row.get::<_, String>("app_type"),
            icon: row.get::<_, Option<String>>("icon").unwrap_or_default(),
            // 5 处手写有 unwrap_or_default()/unwrap_or(false) 两种写法，
            // 对 Option<bool> 二者等价（None→false），统一为 unwrap_or_default 无损。
            enabled: row.get::<_, Option<bool>>("enabled").unwrap_or_default(),
            manager: row.get::<_, Option<String>>("manager").unwrap_or_default(),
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

    const DTO_SRC: &str = include_str!("application_info_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    const FUNCS: [&str; 5] = [
        "application_id",
        "appinfo_alias_alias",
        "appinfo_get_user_publish_appId",
        "appinfo_appId_icon_size_size",
        "appinfo_id",
    ];

    /// serde 键（camelCase）必须与每个目标函数 SELECT 别名的归一化结果一一对应。
    #[test]
    fn dto_contract_app_info_row_fields_match_select() {
        let keys = serialized_keys(&AppInfoRow::default());
        for name in FUNCS {
            let body = function_body(LIB_SRC, name);
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            assert_eq!(sets.len(), 1, "{name}: 期望恰好 1 个 SELECT 投影");
            assert_fields_match_aliases(&keys, &sets[0], &[]);
        }
    }

    /// from_row 只能读这 6 个真实列，漏列会运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_app_info_row_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 AppInfoRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["alias", "app_type", "enabled", "icon", "id", "manager"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 逐字段 NULL 语义：文本列 NULL→""，布尔列 enabled NULL→false。
    #[test]
    fn dto_contract_app_info_row_null_semantics() {
        let v = serde_json::to_value(AppInfoRow::default()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 6, "DTO 必须恰好 6 键");
        let expected = serde_json::json!({
            "id": "",
            "alias": "",
            "appType": "",
            "icon": "",
            "enabled": false,
            "manager": "",
        });
        assert_eq!(&v, &expected, "各字段 NULL 语义不符手写代码");
    }
}
