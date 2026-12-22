// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 删除回执 `{"deleted": true}` 的强类型 DTO（C3，t903）。
//!
//! cms 里 17 处删除类 handler / helper 此前各自手写
//! `Map::from_iter([("deleted".to_string(), Value::Bool(true))])`，排版还不统一
//! （单行、多行 tuple 两种）。这些回执没有行来源，值恒为 true，响应键形状只有
//! 一处定义即可。

use serde::Serialize;

/// 删除回执的一行：`{"deleted": true}`。
///
/// 没有行来源：这些 handler 只做软删/硬删并返回常量回执，不查询任何行，因此
/// 不提供 `from_row`。值恒为 `true`（删除成功才会走到回执；失败走 `AppError`）。
/// handler 里刻意写字面量 `DeletedRow { deleted: true }`：字段清单工具只把
/// **字面量构造**计入键（t885 口径），改写成方法调用会让这些 handler 从快照里
/// 整条消失。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct DeletedRow {
    pub deleted: bool,
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::serialized_keys;

    use super::DeletedRow;

    const LIB_SRC: &str = include_str!("../lib.rs");

    /// 17 个删除回执的函数名（与 lib.rs 里的字面量构造一一对应）。
    const FAMILY: [&str; 17] = [
        "delete_by_id",
        "soft_delete_after_gate",
        "design_appdict_id_mockdeletetoget",
        "appdict_data_write",
        "templateform_id_mockdeletetoget",
        "document_u2_delete",
        "comment_u2_delete",
        "fileinfo_u2_delete",
        "form_u2_delete",
        "script_u2_delete",
        "templateform_u2_delete",
        "view_u2_delete",
        "viewcategory_u2_delete",
        "viewfieldconfig_u2_delete",
        "appinfo_u2_delete",
        "design_appdict_delete_u3",
        "file_delete_u3",
    ];

    /// 截取单个函数体：从 `async fn name(` 起，到下一个顶层函数定义行（`fn` /
    /// `async fn` / `pub async fn`）前为止。比 contract::function_body 更严：
    /// 非 pub 的 helper 也会在下一个非 pub 函数处截断。
    fn handler_body<'a>(src: &'a str, name: &str) -> &'a str {
        let needle = format!("async fn {name}(");
        let start = src
            .find(&needle)
            .unwrap_or_else(|| panic!("源码中找不到函数 {name}"));
        let rest = &src[start..];
        let end = ["\nasync fn ", "\npub async fn ", "\nfn "]
            .iter()
            .filter_map(|anchor| rest[1..].find(anchor).map(|e| e + 1))
            .min()
            .unwrap_or(rest.len());
        &rest[..end]
    }

    /// serde 键恰好一个 deleted，且是布尔；形状稳定。
    #[test]
    fn deleted_row_serializes_exactly_one_bool_key() {
        let value = serde_json::to_value(DeletedRow { deleted: true }).expect("可序列化");
        let obj = value.as_object().expect("必须是对象");
        assert_eq!(obj.len(), 1, "只允许一个键：{value}");
        assert_eq!(obj.get("deleted"), Some(&serde_json::json!(true)));
        assert!(
            obj.get("deleted").and_then(|v| v.as_bool()).is_some(),
            "deleted 必须是布尔而不是数字/字符串：{value}"
        );
        assert_eq!(
            serialized_keys(&DeletedRow { deleted: true }),
            ["deleted".to_string()]
        );
    }

    /// 默认值仍是布尔 false（不是 null），能区分真假回执。
    #[test]
    fn deleted_row_default_is_false_bool() {
        let value = serde_json::to_value(DeletedRow::default()).expect("可序列化");
        assert_eq!(value, serde_json::json!({ "deleted": false }));
    }

    /// 每个目标函数恰构造 1 次 `DeletedRow { deleted: true }`，且不再残留手写
    /// deleted 映射；全文件字面量总数恰等于 FAMILY 长度。
    #[test]
    fn deleted_row_used_exactly_once_per_handler() {
        assert_eq!(
            LIB_SRC.matches("DeletedRow { deleted: true }").count(),
            FAMILY.len(),
            "lib.rs 里 DeletedRow 字面量总数必须与 FAMILY 一致（防止漏列/多列 handler）"
        );
        for name in FAMILY {
            let body = handler_body(LIB_SRC, name);
            assert_eq!(
                body.matches("DeletedRow { deleted: true }").count(),
                1,
                "{name}: 必须恰好 1 次 DeletedRow 字面量构造"
            );
            assert!(
                !body.contains("\"deleted\".to_string()"),
                "{name}: 仍残留手写 deleted 映射"
            );
        }
    }
}
