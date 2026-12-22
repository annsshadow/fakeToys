// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 删除回执 `{"id": "...", "deleted": true}` 的强类型 DTO（C3，t924）。
//!
//! 取证：`file_assemble_control` 里 11 处删除类 handler 手写同一形状
//! `Map::from_iter([("id", Value::String(id)), ("deleted", Value::Bool(true))])`。
//! `id` 是 handler 的局部值（路径参数，或刚删除那一行的 id），`deleted` 恒为**常量
//! true**（删除成功才走到回执，失败走 `AppError`）。没有查询行来源，故不提供
//! `from_row`。
//!
//! 同一文件另有两处 `deleted` 回执**形状不同**、刻意不进本族：
//! 一处只有 `{"deleted": <删除条数>}`（计算值），一处是 `{"value": true, "deleted": <条数>}`。

use serde::Serialize;

/// 删除回执的一行：`{"id": "<id>", "deleted": true}`。
///
/// handler 里刻意写字面量 `IdDeleted { id, deleted: true }`：字段清单工具只把
/// **字面量构造**计入键（t885 口径），改写成方法调用会让 handler 从快照里消失。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct IdDeleted {
    pub id: String,
    pub deleted: bool,
}

#[cfg(test)]
mod dto_contract_tests {
    use crate::dto::contract::serialized_keys;

    use super::IdDeleted;

    const LIB_SRC: &str = include_str!("../lib.rs");

    /// 8 个 handler、共 11 处字面量（`recycle_id_delete` 3 处、`u2_file_delete_by_id` 2 处，其余各 1）。
    const FAMILY: [(&str, usize); 8] = [
        ("delete_file", 1),
        ("delete_file_entity", 1),
        ("recycle_id_delete", 3),
        ("u2_attachment_delete", 1),
        ("u2_attachment2_delete", 1),
        ("u2_file_delete_by_id", 2),
        ("u2_folder_delete", 1),
        ("u2_share_delete", 1),
    ];

    /// 截取单个函数体：到下一个顶层函数定义行为止。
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

    /// serde 键恰好 id、deleted，且 deleted 是布尔。
    #[test]
    fn id_deleted_serializes_exactly_two_keys() {
        let value = serde_json::to_value(IdDeleted {
            id: "abc".to_string(),
            deleted: true,
        })
        .expect("可序列化");
        let obj = value.as_object().expect("必须是对象");
        assert_eq!(obj.len(), 2, "只允许 id/deleted 两个键：{value}");
        assert_eq!(obj.get("id"), Some(&serde_json::json!("abc")));
        assert_eq!(obj.get("deleted"), Some(&serde_json::json!(true)));
        assert!(
            obj.get("deleted").and_then(|v| v.as_bool()).is_some(),
            "deleted 必须是布尔而不是数字/字符串：{value}"
        );
        // serde_json::Map 默认是 BTreeMap ⇒ 键按字母序。
        assert_eq!(
            serialized_keys(&IdDeleted {
                id: "abc".to_string(),
                deleted: true,
            }),
            ["deleted".to_string(), "id".to_string()]
        );
    }

    /// false 仍序列化为布尔 false（不是 null）。
    #[test]
    fn id_deleted_false_stays_bool() {
        let value = serde_json::to_value(IdDeleted {
            id: "abc".to_string(),
            deleted: false,
        })
        .expect("可序列化");
        assert_eq!(value, serde_json::json!({ "id": "abc", "deleted": false }));
    }

    /// 每处都替换干净：总数恰 11，逐 handler 处数符合，且无残留手写 id/deleted 映射。
    #[test]
    fn id_deleted_used_once_per_site() {
        assert_eq!(
            LIB_SRC.matches("IdDeleted {").count(),
            FAMILY.iter().map(|(_, n)| n).sum::<usize>(),
            "lib.rs 里 IdDeleted 字面量总数必须与 FAMILY 一致"
        );
        for (name, want) in FAMILY {
            let body = handler_body(LIB_SRC, name);
            assert_eq!(
                body.matches("IdDeleted {").count(),
                want,
                "{name}: 处数不符"
            );
            assert!(
                !body.contains("(\"id\".to_string(), Value::String(id))"),
                "{name}: 仍残留手写 id 映射"
            );
            assert!(
                !body.contains("(\"deleted\".to_string(), Value::Bool(true))"),
                "{name}: 仍残留手写 deleted 映射"
            );
        }
    }

    /// 每处字面量都回传 handler 的 id 且 deleted: true（忽略排版空白）。
    #[test]
    fn id_deleted_literal_passes_handler_id() {
        for (i, segment) in LIB_SRC.split("IdDeleted {").skip(1).enumerate() {
            let body = segment.split('}').next().unwrap_or(segment);
            let normalized = body.split_whitespace().collect::<Vec<_>>().join(" ");
            assert_eq!(
                normalized,
                "id, deleted: true",
                "第 {} 处 IdDeleted 字面量必须回传 id 且 deleted: true，实际：{normalized}",
                i + 1
            );
        }
    }
}
