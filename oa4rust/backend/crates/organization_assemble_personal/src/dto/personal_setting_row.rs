// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! auth_person 个人设置的 5 键稀疏行 DTO（mobile/email/icon/theme/lang）。
//! 对应 lib.rs 中 user_setting 的 Map::new() + 逐字段 if let Some 插入。
//! 列名与 SELECT 别名一致；NULL 语义是「字段缺席」——Option<String>=None 时
//! 借 serde skip_serializing_if 不输出该键，与手写 if let Some 完全等价。

use deadpool_postgres::tokio_postgres::Row;

#[derive(Debug, Default, serde::Serialize)]
pub struct PersonalSettingRow {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mobile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
}

impl PersonalSettingRow {
    /// 从一行 5 列（mobile, email, icon, theme, lang）的 SELECT 结果构造 DTO。
    pub fn from_row(row: &Row) -> Self {
        Self {
            mobile: row.get::<_, Option<String>>("mobile"),
            email: row.get::<_, Option<String>>("email"),
            icon: row.get::<_, Option<String>>("icon"),
            theme: row.get::<_, Option<String>>("theme"),
            lang: row.get::<_, Option<String>>("lang"),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, function_body, row_get_columns, select_aliases,
        serialized_keys,
    };

    use super::*;

    const DTO_SRC: &str = include_str!("personal_setting_row.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    fn full() -> PersonalSettingRow {
        PersonalSettingRow {
            mobile: Some(String::new()),
            email: Some(String::new()),
            icon: Some(String::new()),
            theme: Some(String::new()),
            lang: Some(String::new()),
        }
    }

    /// serde 键必须与 user_setting 的 SELECT 别名一一对应。
    #[test]
    fn dto_contract_personal_setting_fields_match_select() {
        let keys = serialized_keys(&full());
        let body = function_body(LIB_SRC, "user_setting");
        let aliases = select_aliases(body, "SELECT ", " FROM ");
        assert_fields_match_aliases(&keys, &aliases, &[]);
    }

    /// from_row 只能读这 5 个真实列。
    #[test]
    fn dto_contract_personal_setting_from_row_columns_match_fields() {
        let from = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 PersonalSettingRow::from_row")..];
        let cols = row_get_columns(from);
        assert_eq!(
            cols,
            ["email", "icon", "lang", "mobile", "theme"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 逐字段 NULL 语义：NULL→字段缺席（空对象），全 Some→恰好 5 键。
    #[test]
    fn dto_contract_personal_setting_null_semantics() {
        let empty = serde_json::to_value(PersonalSettingRow::default()).expect("DTO 必须可序列化");
        assert_eq!(
            &empty,
            &serde_json::json!({}),
            "全 NULL 时必须输出空对象（缺席语义）"
        );

        let v = serde_json::to_value(full()).expect("DTO 必须可序列化");
        let obj = v.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 5, "全 Some 时必须恰好 5 键");
        let expected = serde_json::json!({
            "mobile": "", "email": "", "icon": "", "theme": "", "lang": "",
        });
        assert_eq!(&v, &expected, "各字段 NULL 语义不符手写代码");
    }
}
