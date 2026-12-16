// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 推送设备行 DTO：`{id, userId, platform, token}` 四键。
//!
//! `device_list` / `device_get` 两处用完全相同的手写 `Map::from_iter` 映射这四键；
//! SELECT 恰好取 `id, user_id, platform, token` 四列，投影已是最小集（无冗余列可
//! 收窄）。统一到本 DTO 后仅消除手写映射，键名与 NULL 语义仍与 legacy 逐列一致。
//!
//! NULL 语义严格复刻 legacy：四列全部用裸 `row.get`（NULL → panic），与旧代码一致，
//! 不改成 `Option<String>` + `unwrap_or_default`。
//!
//! `device_create` 是 INSERT 后的入参回显（无 Row），无法用 `from_row` 收敛，保留
//! 手写并在 crate 的 DTO_CONVERSION_NOTES.md 注明。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 推送设备行。字段名保持 legacy 驼峰。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRow {
    pub id: String,
    pub user_id: String,
    pub platform: String,
    pub token: String,
}

impl DeviceRow {
    /// 从一行四列（id, user_id, platform, token）构造 DTO。
    /// 逐列复刻 legacy 的 NULL 语义：四列全部裸 get（NULL → panic）。
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            user_id: row.get("user_id"),
            platform: row.get("platform"),
            token: row.get("token"),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{
        assert_fields_match_aliases, function_body, row_get_columns, select_aliases_all,
        serialized_keys,
    };

    use super::DeviceRow;

    const DTO_SRC: &str = include_str!("device.rs");
    const LIB_SRC: &str = include_str!("../lib.rs");

    /// 从 `fn from_row` 起到测试模块边界的源码片段（仅实现本身，避免测试断言里的
    /// 模拟 `row.get("...")` 字符串污染列抽取）。
    fn from_row_src() -> &'static str {
        let tail = &DTO_SRC[DTO_SRC
            .find("fn from_row")
            .expect("找不到 DeviceRow::from_row")..];
        &tail[..tail.find("#[cfg(test)]").expect("找不到测试模块边界")]
    }

    /// serde 键必须与两个目标函数的主 SELECT 投影别名一一对应。
    /// `device_get` 另有一条 `SELECT EXISTS(...)` 存在性子查询，只取含 token 的
    /// 四列主投影核对。
    #[test]
    fn dto_contract_device_row_fields_match_select() {
        let keys = serialized_keys(&DeviceRow::default());
        assert_eq!(
            keys,
            ["id", "platform", "token", "userId"],
            "DTO 序列化键必须与 legacy JSON 键一致"
        );
        for name in ["device_list", "device_get"] {
            let body = function_body(LIB_SRC, name);
            let sets = select_aliases_all(body, "SELECT ", " FROM ");
            let main = sets
                .iter()
                .find(|aliases| aliases.iter().any(|a| a == "token"))
                .unwrap_or_else(|| panic!("{name}: 找不到含 token 的四列主投影"));
            assert_fields_match_aliases(&keys, main, &[]);
        }
    }

    /// from_row 只能读这四列，漏列会在运行期 panic，多列会破坏列契约。
    #[test]
    fn dto_contract_device_row_from_row_columns_match_fields() {
        let cols = row_get_columns(from_row_src());
        assert_eq!(
            cols,
            ["id", "platform", "token", "user_id"],
            "from_row 读的列必须与 SELECT 投影别名完全一致"
        );
    }

    /// 逐列锁定 NULL 语义：四列全为裸 get（NULL→panic），禁止被改成 Option。
    #[test]
    fn dto_contract_device_row_null_semantics_per_field() {
        let flat: String = from_row_src()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        for col in ["id", "user_id", "platform", "token"] {
            let bare = format!("row.get(\"{col}\")");
            assert!(flat.contains(&bare), "{col} 必须保持裸 get（NULL → panic）");
            assert!(
                !flat.contains(&format!("Option<String>>(\"{col}\")")),
                "{col} 不得改成 Option（会改变 NULL 语义）"
            );
        }
    }
}
