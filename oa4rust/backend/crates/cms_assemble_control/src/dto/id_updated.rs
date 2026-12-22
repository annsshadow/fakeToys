// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `["id","updated"]` 写回执族的强类型 DTO（C3，t912）。
//!
//! cms 里 7 个 update 类 handler 此前各自手写
//! `Map::from_iter([("id".to_string(), Value::String(id)),
//! ("updated".to_string(), Value::Bool(true))])`。
//!
//! 取证结论：**这 7 处都不是查询行**。`id` 是路径参数（或请求里拿到的 id），
//! `updated` 是常量 `true`（写操作已生效），没有任何 SELECT 列。因此本 DTO
//! 不提供 `from_row`：写一个 from_row 只能从行里编造两列，属于伪实现。
//! 失败路径走 `AppError` / `ActionResult::error`，不会走到这个回执。

use serde::Serialize;

/// 写回执的一行：`{"id": "...", "updated": true}`。
///
/// 没有行来源，所以没有 `from_row`。handler 里刻意写字面量构造
/// `IdUpdated { id, updated: true }`：字段清单工具只把**字面量构造**计入键
/// （t885 口径），改写成方法调用会让这些 handler 从快照里整条消失。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IdUpdated {
    pub id: String,
    pub updated: bool,
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::serialized_keys;

    use super::IdUpdated;

    const LIB_SRC: &str = include_str!("../lib.rs");

    /// 7 个写回执 handler（与 lib.rs 里的字面量构造一一对应）。
    const FAMILY: [&str; 7] = [
        "document_u2_update",
        "file_u2_update",
        "script_u2_update",
        "view_u2_update",
        "viewfieldconfig_u2_update",
        "design_appdict_update_u3",
        "file_update_u3",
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

    /// serde 键恰好 id、updated，形状稳定（id 字符串、updated 布尔）。
    #[test]
    fn id_updated_serializes_exactly_two_keys() {
        let value = serde_json::to_value(IdUpdated {
            id: "abc".to_string(),
            updated: true,
        })
        .expect("可序列化");
        let obj = value.as_object().expect("必须是对象");
        assert_eq!(obj.len(), 2, "只允许 id/updated 两个键：{value}");
        assert_eq!(obj.get("id"), Some(&serde_json::json!("abc")));
        assert_eq!(obj.get("updated"), Some(&serde_json::json!(true)));
        assert!(
            obj.get("updated").and_then(|v| v.as_bool()).is_some(),
            "updated 必须是布尔而不是数字/字符串：{value}"
        );
        assert_eq!(
            serialized_keys(&IdUpdated {
                id: "abc".to_string(),
                updated: true,
            }),
            ["id".to_string(), "updated".to_string()]
        );
    }

    /// false 仍序列化为布尔 false（不是 null），能区分真假回执。
    #[test]
    fn id_updated_false_stays_bool() {
        let value = serde_json::to_value(IdUpdated {
            id: "abc".to_string(),
            updated: false,
        })
        .expect("可序列化");
        assert_eq!(value, serde_json::json!({ "id": "abc", "updated": false }));
    }

    /// 每个目标函数恰构造 1 次，且不再残留手写 updated 映射；总数恰 7。
    #[test]
    fn id_updated_used_exactly_once_per_handler() {
        assert_eq!(
            LIB_SRC.matches("IdUpdated {").count(),
            FAMILY.len(),
            "lib.rs 里 IdUpdated 字面量总数必须与 FAMILY 一致（防止漏列/多列 handler）"
        );
        for name in FAMILY {
            let body = handler_body(LIB_SRC, name);
            assert_eq!(
                body.matches("IdUpdated {").count(),
                1,
                "{name}: 必须恰好 1 次 IdUpdated 字面量构造"
            );
            assert!(
                !body.contains("\"updated\".to_string()"),
                "{name}: 仍残留手写 updated 映射"
            );
        }
    }

    /// 所有字面量都必须报告 updated: true：写回执只在成功路径产生，
    /// 不允许出现 false（也防止后续复制粘贴出错）。
    #[test]
    fn id_updated_always_reports_true() {
        for (i, segment) in LIB_SRC.split("IdUpdated {").skip(1).enumerate() {
            let body = segment.split('}').next().unwrap_or(segment);
            assert!(
                body.contains("updated: true"),
                "第 {} 处 IdUpdated 字面量没有报告 updated: true：{body}",
                i + 1
            );
            assert!(
                !body.contains("updated: false"),
                "第 {} 处 IdUpdated 字面量报告了 false（写回执只能是 true）：{body}",
                i + 1
            );
        }
    }
}
