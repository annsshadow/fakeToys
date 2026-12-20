// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `{"id": "<id>"}` 创建回执的强类型 DTO（C3，t917）。
//!
//! cms 里 6 个 create/insert 类 handler 此前各自手写
//! `Map::from_iter([("id".to_string(), Value::String(id))])`。
//!
//! 为什么不在 cms 侧复用 processplatform_assemble_surface 的 `IdRow`：
//! 那边的 `dto` 模块是私有的（`lib.rs: mod dto;`、`dto/mod.rs:
//! pub(crate) mod id_row;`），跨 crate 不可见；cms 也没有依赖该 crate。
//! 为一个只有 id 的 DTO 引入重依赖、或去放宽别家 crate 的可见性都不划算，
//! 所以 cms 侧保留同形的独立 DTO。

use serde::Serialize;

/// 只有 id 的响应行：创建 / 上传 / 保存类 handler 的回执。
///
/// NULL 语义不适用：id 由服务端生成（uuid / 序列号），不会为 NULL。这些
/// handler 也没有查询行，所以不提供 `from_row`。
///
/// handler 里刻意写成 `IdRow { id }` 字面量：字段清单工具只把**字面量构造**
/// 计入键（t885 口径），改写成方法调用会让这些 handler 从快照里整条消失。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct IdRow {
    pub id: String,
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::serialized_keys;

    use super::IdRow;

    const LIB_SRC: &str = include_str!("../lib.rs");

    /// 6 个创建回执 handler（与 lib.rs 里的字面量构造一一对应）。
    const FAMILY: [&str; 6] = [
        "input_create_impl",
        "input_cover_impl",
        "templateform_u2_create",
        "view_u2_create",
        "viewcategory_u2_create",
        "design_appdict_create_u3",
    ];

    /// 截取单个函数体：从 `async fn name(` 起，到下一个顶层函数定义行前为止。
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

    /// serde 键恰好一个 id，且是字符串；形状稳定。
    #[test]
    fn id_row_serializes_exactly_one_key_id() {
        let value = serde_json::to_value(IdRow {
            id: "abc".to_string(),
        })
        .expect("可序列化");
        let obj = value.as_object().expect("必须是对象");
        assert_eq!(obj.len(), 1, "只允许一个键：{value}");
        assert_eq!(obj.get("id"), Some(&serde_json::json!("abc")));
        assert!(
            obj.get("id").and_then(|v| v.as_str()).is_some(),
            "id 必须是字符串而不是数字/null：{value}"
        );
        assert_eq!(
            serialized_keys(&IdRow {
                id: "abc".to_string()
            }),
            ["id".to_string()]
        );
    }

    /// 默认值是空串而不是 null（id 非空来源，NULL 语义不适用）。
    #[test]
    fn id_row_default_is_empty_string_not_null() {
        let value = serde_json::to_value(IdRow::default()).expect("可序列化");
        assert_eq!(value, serde_json::json!({ "id": "" }));
    }

    /// 每个目标函数恰构造 1 次，且不再残留手写 id 映射；总数恰 6。
    #[test]
    fn id_row_used_exactly_once_per_handler() {
        assert_eq!(
            LIB_SRC.matches("IdRow {").count(),
            FAMILY.len(),
            "lib.rs 里 IdRow 字面量总数必须与 FAMILY 一致（防止漏列/多列 handler）"
        );
        for name in FAMILY {
            let body = handler_body(LIB_SRC, name);
            assert_eq!(
                body.matches("IdRow {").count(),
                1,
                "{name}: 必须恰好 1 次 IdRow 字面量构造"
            );
            assert!(
                !body.contains("\"id\".to_string()"),
                "{name}: 仍残留手写 id 映射"
            );
        }
    }

    /// 每一处字面量都必须原样回传 handler 的 id（不允许改成常量或别的值）。
    #[test]
    fn id_row_literal_passes_handler_id() {
        for (i, segment) in LIB_SRC.split("IdRow {").skip(1).enumerate() {
            let body = segment.split('}').next().unwrap_or(segment).trim();
            assert_eq!(
                body,
                "id",
                "第 {} 处 IdRow 字面量必须原样回传 id，实际是：{body}",
                i + 1
            );
        }
    }
}
