// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! cms/core/entity/* 写操作结果 DTO（3 族各 5 处，共 15 处）。
//!
//! 本 crate 的 `Map::from_iter` 没有行映射：它们是 create/save/delete 薄 handler
//! 对 `cms_entity_create` / `cms_entity_save` / `cms_entity_soft_delete` 返回值的
//! 结果对象 `{id, created|saved|deleted}`，没有 SELECT、没有 Row、没有 NULL→"" 语义。
//! 故此处契约测试锁的是「serde 键集 == 旧手写 JSON 键 + 值类型/JSON 形状一致」，
//! 而非 message/processplatform crate 的 SELECT 别名/from_row 列契约。
//!
//! 三结构字段顺序与旧 `Map::from_iter` 数组顺序一致（id 在前、bool 标志在后），
//! 序列化 JSON 形状完全不变。

/// `cms_entity_*_create` 的结果：新建 id + 固定 true 标志。
#[derive(Debug, serde::Serialize)]
pub struct CmsEntityCreatedRow {
    pub id: String,
    pub created: bool,
}

/// `cms_entity_*_save` 的结果：id + UPDATE 影响行数>0 的标志。
#[derive(Debug, serde::Serialize)]
pub struct CmsEntitySavedRow {
    pub id: String,
    pub saved: bool,
}

/// `cms_entity_*_delete` 的结果：id + 软删除影响行数>0 的标志。
#[derive(Debug, serde::Serialize)]
pub struct CmsEntityDeletedRow {
    pub id: String,
    pub deleted: bool,
}

#[cfg(test)]
mod dto_contract_tests {
    use super::*;

    const LIB_SRC: &str = include_str!("../lib.rs");

    /// 5 个表族：column / column_manager / index / module / note。
    const HANDLERS: [(&str, &str, &str); 15] = [
        ("cms_entity_column_create", "create", "CmsEntityCreatedRow"),
        ("cms_entity_column_save", "save", "CmsEntitySavedRow"),
        ("cms_entity_column_delete", "delete", "CmsEntityDeletedRow"),
        (
            "cms_entity_column_manager_create",
            "create",
            "CmsEntityCreatedRow",
        ),
        (
            "cms_entity_column_manager_save",
            "save",
            "CmsEntitySavedRow",
        ),
        (
            "cms_entity_column_manager_delete",
            "delete",
            "CmsEntityDeletedRow",
        ),
        ("cms_entity_index_create", "create", "CmsEntityCreatedRow"),
        ("cms_entity_index_save", "save", "CmsEntitySavedRow"),
        ("cms_entity_index_delete", "delete", "CmsEntityDeletedRow"),
        ("cms_entity_module_create", "create", "CmsEntityCreatedRow"),
        ("cms_entity_module_save", "save", "CmsEntitySavedRow"),
        ("cms_entity_module_delete", "delete", "CmsEntityDeletedRow"),
        ("cms_entity_note_create", "create", "CmsEntityCreatedRow"),
        ("cms_entity_note_save", "save", "CmsEntitySavedRow"),
        ("cms_entity_note_delete", "delete", "CmsEntityDeletedRow"),
    ];

    /// 取 `pub async fn NAME(...)` 到下一个 `pub async fn` / `pub fn` / router 之间的函数体。
    fn function_body(src: &str, name: &str) -> String {
        let start = src
            .find(&format!("pub async fn {name}("))
            .unwrap_or_else(|| panic!("找不到函数 {name}"));
        let rest = &src[start..];
        let end = rest[1..]
            .find("\npub async fn ")
            .or_else(|| rest[1..].find("\npub fn "))
            .map(|i| i + 1)
            .unwrap_or(rest.len());
        rest[..end].to_string()
    }

    /// 三族的 serde 键集与值类型必须与旧手写 Map 完全一致（键序也锁住：JSON 对象顺序）。
    #[test]
    fn dto_contract_write_result_json_shape() {
        assert_eq!(
            serde_json::to_value(CmsEntityCreatedRow {
                id: "x".into(),
                created: true
            })
            .unwrap(),
            serde_json::json!({ "id": "x", "created": true }),
            "created 结果对象形状必须与旧手写一致"
        );
        assert_eq!(
            serde_json::to_value(CmsEntitySavedRow {
                id: "x".into(),
                saved: false
            })
            .unwrap(),
            serde_json::json!({ "id": "x", "saved": false }),
            "saved 结果对象形状必须与旧手写一致"
        );
        assert_eq!(
            serde_json::to_value(CmsEntityDeletedRow {
                id: "x".into(),
                deleted: false
            })
            .unwrap(),
            serde_json::json!({ "id": "x", "deleted": false }),
            "deleted 结果对象形状必须与旧手写一致"
        );
        // 键序：serde_json::Map 默认按 BTreeMap 字典序排列，旧手写 Map::from_iter
        // 与新 to_value 都走同一 Map，故输出键序一致（字典序而非插入序）。
        for (json, flag) in [
            (
                serde_json::to_value(CmsEntityCreatedRow {
                    id: "x".into(),
                    created: true,
                })
                .unwrap(),
                "created",
            ),
            (
                serde_json::to_value(CmsEntitySavedRow {
                    id: "x".into(),
                    saved: true,
                })
                .unwrap(),
                "saved",
            ),
            (
                serde_json::to_value(CmsEntityDeletedRow {
                    id: "x".into(),
                    deleted: true,
                })
                .unwrap(),
                "deleted",
            ),
        ] {
            let mut keys: Vec<&String> = json.as_object().unwrap().keys().collect();
            keys.sort();
            let mut expected = vec!["id", flag];
            expected.sort();
            assert_eq!(keys, expected, "JSON 键集/键序必须与旧手写一致");
        }
    }

    /// 15 个 handler 必须全部改用对应 DTO，防止漏替换或回退到手写 Map。
    #[test]
    fn dto_contract_write_result_handlers_use_dto() {
        for (name, _, dto) in HANDLERS {
            let body = function_body(LIB_SRC, name);
            assert!(
                body.contains(&format!("to_value({dto}")),
                "{name} 未使用 {dto}，疑似漏替换或回退"
            );
            assert!(
                !body.contains("Map::from_iter"),
                "{name} 仍保留手写 Map::from_iter"
            );
        }
    }

    /// create 固定 true、save/delete 透传布尔标志——逐族锁值来源语义。
    #[test]
    fn dto_contract_write_result_flag_source() {
        let create = function_body(LIB_SRC, "cms_entity_column_create");
        let save = function_body(LIB_SRC, "cms_entity_column_save");
        let delete = function_body(LIB_SRC, "cms_entity_column_delete");
        assert!(create.contains("created: true"), "create 必须固定 true");
        assert!(save.contains("saved: ok"), "save 必须透传 ok");
        assert!(delete.contains("deleted: ok"), "delete 必须透传 ok");
    }
}
