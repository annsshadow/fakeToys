// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! x_cms_surface_appdict 的 7 键行 DTO
//! （id/appInfoFlag/appDictFlag/pathLevels/dataValue/creator/createTime）。
//!
//! 对应 lib.rs 中 `appdict_row_to_value` 这一处手写映射，它被 3 个 handler 共用：
//! `searchfilter_list_publish_filter_category_categoryId`、
//! `anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag`、
//! `anonymous_surface_appdict_list_appInfo_appInfoFlag`。
//!
//! 收益是「同一形状复用 3 处」：三处 SELECT 投影完全相同（7 列），helper 是唯一手写点。
//!
//! NULL 语义逐字段复刻手写代码：
//! - `id` / `app_info_flag` / `app_dict_flag`：裸 `row.get`（推断 String），NULL 会 panic；保持原样；
//! - `path_levels`：`Option<Vec<String>>` + `unwrap_or_default()`，NULL → `[]`（JSON 数组）；
//! - `data_value` / `creator` / `create_time`：`Option<String>` + `unwrap_or_default()`，NULL → `""`。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct AppDictRow {
    pub id: String,
    #[serde(rename = "appInfoFlag")]
    pub app_info_flag: String,
    #[serde(rename = "appDictFlag")]
    pub app_dict_flag: String,
    #[serde(rename = "pathLevels")]
    pub path_levels: Vec<String>,
    #[serde(rename = "dataValue")]
    pub data_value: String,
    pub creator: String,
    #[serde(rename = "createTime")]
    pub create_time: String,
}

impl AppDictRow {
    /// 从一行 7 列（id, app_info_flag, app_dict_flag, path_levels, data_value, creator, create_time）构造。
    pub fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            app_info_flag: row.get("app_info_flag"),
            app_dict_flag: row.get("app_dict_flag"),
            path_levels: row
                .get::<_, Option<Vec<String>>>("path_levels")
                .unwrap_or_default(),
            data_value: row
                .get::<_, Option<String>>("data_value")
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
        assert_fields_match_aliases, row_get_columns, select_aliases_all, serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("app_dict_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    /// 直接调用 `appdict_row_to_value` 的三处：一个共用读 helper + 两个匿名 handler。
    const FUNCS: [&str; 3] = [
        "appdict_data_get",
        "anonymous_surface_appdict_appDictFlag_appInfo_appInfoFlag",
        "anonymous_surface_appdict_list_appInfo_appInfoFlag",
    ];

    /// 经 `appdict_data_get` 间接消费该行的 handler。
    const VIA_HELPER: &str = "searchfilter_list_publish_filter_category_categoryId";

    const ALIASES: [&str; 7] = [
        "app_dict_flag",
        "app_info_flag",
        "create_time",
        "creator",
        "data_value",
        "id",
        "path_levels",
    ];

    fn handler_body(name: &str) -> &'static str {
        let needle = format!("async fn {name}(");
        let start = LIB_SRC
            .find(&needle)
            .unwrap_or_else(|| panic!("源码中找不到函数 {name}"));
        let rest = &LIB_SRC[start..];
        let end = rest[1..]
            .find("\npub async fn ")
            .map(|i| i + 1)
            .unwrap_or(rest.len());
        &rest[..end]
    }

    fn target_projection(name: &str) -> Vec<String> {
        // SQL 用 `\` 续行时，最后一项别名会把反斜杠当成尾 token（解析器不认续行）；
        // 这里只做测试侧归一（与其它 DTO 契约同法），不改 SQL。
        let body = handler_body(name).replace("\\\n", " ");
        let sets = select_aliases_all(&body, "SELECT ", " FROM ");
        sets.iter()
            .find(|aliases| aliases.iter().any(|a| a == "app_info_flag"))
            .unwrap_or_else(|| panic!("{name}: 找不到含 app_info_flag 的数据投影，实际 {sets:?}"))
            .clone()
    }

    /// 契约一：serde 键 == 三处 SELECT 别名集合（全部 7 列）。
    #[test]
    fn dto_contract_app_dict_fields_match_select() {
        let keys = serialized_keys(&AppDictRow::default());
        assert_eq!(
            keys,
            [
                "appDictFlag",
                "appInfoFlag",
                "createTime",
                "creator",
                "dataValue",
                "id",
                "pathLevels"
            ]
        );
        for name in FUNCS {
            assert_fields_match_aliases(&keys, &target_projection(name), &[]);
        }
    }

    /// 契约二：三处投影形状稳定（恰好 7 列，不增不减）。
    #[test]
    fn dto_contract_app_dict_projection_is_stable() {
        let mut expected: Vec<String> = ALIASES.iter().map(|s| s.to_string()).collect();
        expected.sort();
        for name in FUNCS {
            let mut actual = target_projection(name);
            actual.sort();
            assert_eq!(actual, expected, "{name}: 投影漂移");
        }
    }

    /// 契约三：from_row 读的列 == DTO 字段。
    #[test]
    fn dto_contract_app_dict_from_row_columns_match_fields() {
        let impl_src = &DTO_SRC[..DTO_SRC.find("#[cfg(test)]").expect("找不到测试模块边界")];
        let from = &impl_src[impl_src
            .find("fn from_row")
            .expect("找不到 AppDictRow::from_row")..];
        assert_eq!(
            row_get_columns(from),
            [
                "app_dict_flag",
                "app_info_flag",
                "create_time",
                "creator",
                "data_value",
                "id",
                "path_levels"
            ]
        );
    }

    /// 契约四：逐字段 NULL 语义（三列裸 get；path_levels → []；其余 → ""）。
    #[test]
    fn dto_contract_app_dict_null_semantics() {
        let v = serde_json::to_value(AppDictRow::default()).expect("DTO 必须可序列化");
        assert_eq!(
            &v,
            &serde_json::json!({
                "id": "",
                "appInfoFlag": "",
                "appDictFlag": "",
                "pathLevels": [],
                "dataValue": "",
                "creator": "",
                "createTime": "",
            }),
            "各字段 NULL 语义不符手写代码"
        );
        let helper = &LIB_SRC[LIB_SRC
            .find("fn appdict_row_to_value")
            .expect("找不到 appdict_row_to_value")..];
        assert!(
            helper.contains("AppDictRow::from_row(row)"),
            "helper 必须改走 AppDictRow::from_row"
        );
    }

    /// 契约五：helper 唯一手写点，且被恰好 3 个 handler 调用。
    #[test]
    fn dto_contract_app_dict_handlers_use_dto() {
        assert_eq!(
            LIB_SRC.matches("AppDictRow::from_row(").count(),
            1,
            "from_row 只应在 helper 里出现一次"
        );
        for name in FUNCS {
            assert_eq!(
                handler_body(name).matches("appdict_row_to_value").count(),
                1,
                "{name}: 必须恰好调用 1 次 appdict_row_to_value"
            );
        }
        // 第三个消费者经共用 helper 间接触达：该 handler 有多个筛选分支，
        // 每支都走 appdict_data_get，所以只要求「至少一次」。
        assert!(
            handler_body(VIA_HELPER)
                .matches("appdict_data_get(")
                .count()
                >= 1,
            "{VIA_HELPER}: 必须经 appdict_data_get 消费该行"
        );
    }
}
