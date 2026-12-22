// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `{"id": "...", "saved": <bool>}` 保存回执的强类型 DTO（C3，t921）。
//!
//! 5 个 `*_save` handler 此前各自手写
//! `Map::from_iter([("id".to_string(), Value::String(id)),
//! ("saved".to_string(), Value::Bool(saved))])`。
//!
//! 取证：`id` 是路径参数（`axum::extract::Path<String>`），`saved` 是
//! `shared::crud_save` 的布尔返回值（更新是否命中行），**不是常量**；
//! 没有查询行，故不提供 `from_row`。

use serde::Serialize;

/// 保存回执的一行：`{"id": "<id>", "saved": <bool>}`。
///
/// handler 里刻意写字面量 `IdSaved { id, saved }`：字段清单工具只把
/// **字面量构造**计入键（t885 口径），改写成方法调用会让 handler 从快照里消失。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct IdSaved {
    pub id: String,
    pub saved: bool,
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::{function_body, serialized_keys};

    use super::IdSaved;

    const LIB_SRC: &str = include_str!("../lib.rs");

    /// 6 个保存回执 handler（与 lib.rs 里的字面量构造一一对应）。
    const FAMILY: [&str; 6] = [
        "dict_save",
        "form_save",
        "xform_save",
        "view_save",
        "templateform_save",
        // t934：同一 crate 里这只 handler 也回 {id, saved:true}，此前手写未复用。
        "categoryinfo_ext_content_save_u3",
    ];

    /// serde 键恰好 id、saved，形状稳定。
    #[test]
    fn id_saved_serializes_exactly_two_keys() {
        let value = serde_json::to_value(IdSaved {
            id: "abc".to_string(),
            saved: true,
        })
        .expect("可序列化");
        let obj = value.as_object().expect("必须是对象");
        assert_eq!(obj.len(), 2, "只允许 id/saved 两个键：{value}");
        assert_eq!(obj.get("id"), Some(&serde_json::json!("abc")));
        assert_eq!(obj.get("saved"), Some(&serde_json::json!(true)));
        assert!(
            obj.get("saved").and_then(|v| v.as_bool()).is_some(),
            "saved 必须是布尔而不是数字/字符串：{value}"
        );
        assert_eq!(
            serialized_keys(&IdSaved {
                id: "abc".to_string(),
                saved: false,
            }),
            ["id".to_string(), "saved".to_string()]
        );
    }

    /// false 是有效结果（更新未命中行），仍序列化为布尔 false 而不是 null。
    #[test]
    fn id_saved_false_stays_bool() {
        let value = serde_json::to_value(IdSaved {
            id: "abc".to_string(),
            saved: false,
        })
        .expect("可序列化");
        assert_eq!(value, serde_json::json!({ "id": "abc", "saved": false }));
    }

    /// 每个目标函数恰构造 1 次，无残留手写 saved 映射；总数恰 5。
    #[test]
    fn id_saved_used_exactly_once_per_handler() {
        assert_eq!(
            LIB_SRC.matches("IdSaved {").count(),
            FAMILY.len(),
            "lib.rs 里 IdSaved 字面量总数必须与 FAMILY 一致"
        );
        for name in FAMILY {
            let body = function_body(LIB_SRC, name);
            assert_eq!(
                body.matches("IdSaved {").count(),
                1,
                "{name}: 必须恰好 1 次 IdSaved 字面量构造"
            );
            assert!(
                !body.contains("\"saved\".to_string()"),
                "{name}: 仍残留手写 saved 映射"
            );
        }
    }

    /// 每处字面量都原样回传 id 与 saved（忽略排版空白）。
    /// 允许两种逐字形态：既有 `id, saved`，以及 t934 复用处 `id: category_id, saved: true`。
    #[test]
    fn id_saved_literal_passes_handler_values() {
        for (i, segment) in LIB_SRC.split("IdSaved {").skip(1).enumerate() {
            let body = segment.split('}').next().unwrap_or(segment);
            let normalized = body
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .trim_end_matches(',')
                .to_string();
            assert!(
                ["id, saved", "id: category_id, saved: true"].contains(&normalized.as_str()),
                "第 {} 处 IdSaved 字面量必须回传 id 与 saved，实际：{normalized}",
                i + 1
            );
        }
    }
}
