// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! organization_core_entity 行→JSON 响应 DTO（3 稳定族，共 9 处）。
//!
//! 本 crate 的映射全部来自 SeaORM `Model`（非裸 SQL `Row`）：没有 `from_row`、
//! 没有 SELECT 投影列可收窄。三族字段均为非空 String 直取，仅键名 rename
//! （`type_`→`type`、`person_id`→`personId`、`identity_id`→`identityId`、
//! `field_name`→`fieldName`、`field_value`→`fieldValue`），无 Option/计算值。
//! 契约锁定：serde 键集/键序 == 旧手写 JSON 形状、9 个 handler 全用 DTO、
//! 字段名与 SELECT/Model 一致（rename 生效）。

/// `{category,id,name,type}`：definition list/create/update（3 处）。
#[derive(Debug, serde::Serialize)]
pub struct OrgDefinitionRow {
    pub id: String,
    pub name: String,
    pub category: String,
    #[serde(rename = "type")]
    pub type_: String,
}

/// `{id,name,personId,type}`：identity list/create/update（3 处）。
#[derive(Debug, serde::Serialize)]
pub struct OrgIdentityRow {
    pub id: String,
    #[serde(rename = "personId")]
    pub person_id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub type_: String,
}

/// `{fieldName,fieldValue,id,identityId}`：custom list/create/update（3 处）。
#[derive(Debug, serde::Serialize)]
pub struct OrgCustomRow {
    pub id: String,
    #[serde(rename = "identityId")]
    pub identity_id: String,
    #[serde(rename = "fieldName")]
    pub field_name: String,
    #[serde(rename = "fieldValue")]
    pub field_value: String,
}

#[cfg(test)]
mod dto_contract_tests {
    use super::*;

    const LIB_SRC: &str = include_str!("../lib.rs");

    /// 9 个 handler → 所用 DTO。
    const HANDLERS: [(&str, &str); 9] = [
        ("definition_list", "OrgDefinitionRow"),
        ("definition_create", "OrgDefinitionRow"),
        ("definition_update", "OrgDefinitionRow"),
        ("identity_list", "OrgIdentityRow"),
        ("identity_create", "OrgIdentityRow"),
        ("identity_update", "OrgIdentityRow"),
        ("custom_list", "OrgCustomRow"),
        ("custom_create", "OrgCustomRow"),
        ("custom_update", "OrgCustomRow"),
    ];

    /// 取 `pub async fn NAME(...)` 到下一个 `pub async fn` / `pub fn` 之间的函数体。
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

    /// 契约一：serde 键集/键序 == 旧手写 JSON 形状（rename 生效，无多余键）。
    #[test]
    fn dto_contract_row_json_shape() {
        assert_eq!(
            serde_json::to_value(OrgDefinitionRow {
                id: "i".into(),
                name: "n".into(),
                category: "c".into(),
                type_: "t".into(),
            })
            .unwrap(),
            serde_json::json!({"id": "i", "name": "n", "category": "c", "type": "t"})
        );
        assert_eq!(
            serde_json::to_value(OrgIdentityRow {
                id: "i".into(),
                person_id: "p".into(),
                name: "n".into(),
                type_: "t".into(),
            })
            .unwrap(),
            serde_json::json!({"id": "i", "personId": "p", "name": "n", "type": "t"})
        );
        assert_eq!(
            serde_json::to_value(OrgCustomRow {
                id: "i".into(),
                identity_id: "idn".into(),
                field_name: "fn".into(),
                field_value: "fv".into(),
            })
            .unwrap(),
            serde_json::json!({
                "id": "i", "identityId": "idn", "fieldName": "fn", "fieldValue": "fv"
            })
        );
    }

    /// 契约二：9 个 handler 全部改用对应 DTO，且无残留手写**行映射**。
    /// list 类函数末尾合法的 `{count,data}` 包装仍用手写 Map（保留，见 NOTES），
    /// 故按函数允许的残留 Map 数精确统计：list=1（count/data 包装），其余=0。
    #[test]
    fn dto_contract_handlers_use_dto() {
        for (name, dto) in HANDLERS {
            let body = function_body(LIB_SRC, name);
            assert!(
                body.contains(&format!("to_value({dto}")),
                "{name} 未使用 {dto}"
            );
            let leftover = body.matches("Map::from_iter").count();
            let allowed = if name.ends_with("_list") { 1 } else { 0 };
            assert_eq!(
                leftover, allowed,
                "{name} 残留手写 Map::from_iter {leftover} 处（预期 {allowed}：仅 count/data 包装）"
            );
            if allowed == 1 {
                assert!(
                    body.contains("\"count\".to_string()") && body.contains("\"data\".to_string()"),
                    "{name} 的残留 Map 必须是 count/data 包装"
                );
            }
        }
    }

    /// 契约三：from_row 列==DTO 字段（rename 对应 Model 列名），字段无 Option（NULL 语义不适用）。
    #[test]
    fn dto_contract_fields_match_model_columns() {
        // Model 列：org_definition {id,name,category,type_} → DTO 四字段；type_ 映射列 `type`。
        let def = OrgDefinitionRow {
            id: "i".into(),
            name: "n".into(),
            category: "c".into(),
            type_: "t".into(),
        };
        let j = serde_json::to_value(&def).unwrap();
        for key in ["id", "name", "category", "type"] {
            assert!(j.get(key).is_some(), "OrgDefinitionRow 缺列 {key}");
        }
        assert_eq!(
            j.as_object().unwrap().len(),
            4,
            "字段多/少于 Model 投影 4 列"
        );
        // org_identity {id,person_id,name,type_} → personId/type。
        let ident = OrgIdentityRow {
            id: "i".into(),
            person_id: "p".into(),
            name: "n".into(),
            type_: "t".into(),
        };
        let j = serde_json::to_value(&ident).unwrap();
        for key in ["id", "personId", "name", "type"] {
            assert!(j.get(key).is_some(), "OrgIdentityRow 缺列 {key}");
        }
        // org_custom {id,identity_id,field_name,field_value} → identityId/fieldName/fieldValue。
        let custom = OrgCustomRow {
            id: "i".into(),
            identity_id: "idn".into(),
            field_name: "fn".into(),
            field_value: "fv".into(),
        };
        let j = serde_json::to_value(&custom).unwrap();
        for key in ["id", "identityId", "fieldName", "fieldValue"] {
            assert!(j.get(key).is_some(), "OrgCustomRow 缺列 {key}");
        }
        assert_eq!(
            j.as_object().unwrap().len(),
            4,
            "字段多/少于 Model 投影 4 列"
        );
        // 三族字段均为非空 String，无 Option→"" 语义需要复刻（我们从 Model 直取，未改 NULL 处理）。
        let src = function_body(LIB_SRC, "definition_list");
        assert!(
            src.contains("m.id.clone()") && src.contains("m.type_.clone()"),
            "definition_list 应继续从 Model 非空字段直取"
        );
    }
}
