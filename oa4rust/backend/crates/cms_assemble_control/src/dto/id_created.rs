// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `{"id": "...", "created": true}` 创建回执的强类型 DTO（C3，t921）。
//!
//! 5 个 `*_create` handler 此前各自手写
//! `Map::from_iter([("id".to_string(), Value::String(id)),
//! ("created".to_string(), Value::Bool(true))])`。
//!
//! 取证：`id` 是 `shared::crud_create` 返回的服务端生成 id，`created` 是常量
//! `true`；没有查询行，故不提供 `from_row`。

use serde::Serialize;

/// 创建回执的一行：`{"id": "<id>", "created": true}`。
///
/// handler 里刻意写字面量 `IdCreated { id, created: true }`：字段清单工具只把
/// **字面量构造**计入键（t885 口径），改写成方法调用会让 handler 从快照里消失。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct IdCreated {
    pub id: String,
    pub created: bool,
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{function_body, serialized_keys};

    use super::IdCreated;

    const LIB_SRC: &str = include_str!("../lib.rs");

    /// 5 个创建回执 handler（与 lib.rs 里的字面量构造一一对应）。
    const FAMILY: [&str; 5] = [
        "dict_create",
        "form_create",
        "xform_create",
        "view_create",
        "templateform_create",
    ];

    /// serde 键恰好 id、created，形状稳定。
    #[test]
    fn id_created_serializes_exactly_two_keys() {
        let value = serde_json::to_value(IdCreated {
            id: "abc".to_string(),
            created: true,
        })
        .expect("可序列化");
        let obj = value.as_object().expect("必须是对象");
        assert_eq!(obj.len(), 2, "只允许 id/created 两个键：{value}");
        assert_eq!(obj.get("id"), Some(&serde_json::json!("abc")));
        assert_eq!(obj.get("created"), Some(&serde_json::json!(true)));
        assert!(
            obj.get("created").and_then(|v| v.as_bool()).is_some(),
            "created 必须是布尔而不是数字/字符串：{value}"
        );
        assert_eq!(
            serialized_keys(&IdCreated {
                id: "abc".to_string(),
                created: true,
            }),
            // serde_json::Map 默认是 BTreeMap ⇒ 键按字母序，不是字段声明序。
            ["created".to_string(), "id".to_string()]
        );
    }

    /// false 仍序列化为布尔 false（不是 null）。
    #[test]
    fn id_created_false_stays_bool() {
        let value = serde_json::to_value(IdCreated {
            id: "abc".to_string(),
            created: false,
        })
        .expect("可序列化");
        assert_eq!(value, serde_json::json!({ "id": "abc", "created": false }));
    }

    /// 每个目标函数恰构造 1 次，无残留手写 created 映射；总数恰 5。
    #[test]
    fn id_created_used_exactly_once_per_handler() {
        assert_eq!(
            LIB_SRC.matches("IdCreated {").count(),
            FAMILY.len(),
            "lib.rs 里 IdCreated 字面量总数必须与 FAMILY 一致"
        );
        for name in FAMILY {
            let body = function_body(LIB_SRC, name);
            assert_eq!(
                body.matches("IdCreated {").count(),
                1,
                "{name}: 必须恰好 1 次 IdCreated 字面量构造"
            );
            assert!(
                !body.contains("\"created\".to_string()"),
                "{name}: 仍残留手写 created 映射"
            );
        }
    }

    /// 每处字面量都原样回传 id 且报告 created: true（忽略排版空白）。
    #[test]
    fn id_created_literal_reports_true() {
        for (i, segment) in LIB_SRC.split("IdCreated {").skip(1).enumerate() {
            let body = segment.split('}').next().unwrap_or(segment);
            let normalized = body.split_whitespace().collect::<Vec<_>>().join(" ");
            assert_eq!(
                normalized,
                "id, created: true",
                "第 {} 处 IdCreated 字面量必须回传 id 且 created: true，实际：{normalized}",
                i + 1
            );
        }
    }
}
