// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! general_core_entity 行→JSON 响应 DTO（4 稳定族，共 17 处）。
//!
//! 本 crate 的映射全部来自 SeaORM `Model`（非裸 SQL `Row`）：没有 `from_row`、
//! 没有 SELECT 投影列可收窄。故此处契约锁定三件事：
//!   1. serde 键集/键序 == 旧手写 `Map::from_iter` 的 JSON 形状；
//!   2. 每个 handler 确实改用 DTO 且无残留手写 Map；
//!   3. Option 字段 NULL→""、f64 NaN→Number(0) 的逐字段归一语义不变。
//!
//! 字段顺序与旧手写数组一致；serde_json::Map 为 BTreeMap（字典序），输出字节等价。

/// `{application, id, name}`：dict list/create/get/update/delete（5 处）。
#[derive(Debug, serde::Serialize)]
pub struct DictRow {
    pub id: String,
    pub name: String,
    pub application: String,
}

/// `{dictId, id, name, value}`：dict_item list/create/get/update/delete（5 处）。
#[derive(Debug, serde::Serialize)]
pub struct DictItemRow {
    pub id: String,
    #[serde(rename = "dictId")]
    pub dict_id: String,
    pub name: String,
    pub value: String,
}

/// `{createTime, creator, id, mimeType, name, size}`：file get/update/delete/download（4 处）。
#[derive(Debug, serde::Serialize)]
pub struct FileDetailRow {
    pub id: String,
    pub name: String,
    #[serde(rename = "mimeType")]
    pub mime_type: String,
    pub size: i64,
    pub creator: String,
    #[serde(rename = "createTime")]
    pub create_time: String,
}

/// `{amount, createTime, creator, date, id, number, status}`：invoice get/update/delete（3 处）。
#[derive(Debug, serde::Serialize)]
pub struct InvoiceDetailRow {
    pub id: String,
    pub number: String,
    pub date: String,
    pub amount: serde_json::Number,
    pub status: String,
    pub creator: String,
    #[serde(rename = "createTime")]
    pub create_time: String,
}

#[cfg(test)]
mod dto_contract_tests {
    use super::*;

    const LIB_SRC: &str = include_str!("../lib.rs");

    /// 17 个 handler → 所用 DTO。
    const HANDLERS: [(&str, &str); 17] = [
        ("dict_list", "DictRow"),
        ("dict_create", "DictRow"),
        ("dict_get", "DictRow"),
        ("dict_update", "DictRow"),
        ("dict_delete", "DictRow"),
        ("dict_item_list", "DictItemRow"),
        ("dict_item_create", "DictItemRow"),
        ("dict_item_get", "DictItemRow"),
        ("dict_item_update", "DictItemRow"),
        ("dict_item_delete", "DictItemRow"),
        ("file_get", "FileDetailRow"),
        ("file_update", "FileDetailRow"),
        ("file_delete", "FileDetailRow"),
        ("file_download", "FileDetailRow"),
        ("invoice_get", "InvoiceDetailRow"),
        ("invoice_update", "InvoiceDetailRow"),
        ("invoice_delete", "InvoiceDetailRow"),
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

    /// 契约一：serde 键集/键序 == 旧手写 JSON 形状（rename 正确）。
    #[test]
    fn dto_contract_row_json_shape() {
        assert_eq!(
            serde_json::to_value(DictRow {
                id: "i".into(),
                name: "n".into(),
                application: "a".into(),
            })
            .unwrap(),
            serde_json::json!({ "id": "i", "name": "n", "application": "a" })
        );
        assert_eq!(
            serde_json::to_value(DictItemRow {
                id: "i".into(),
                dict_id: "d".into(),
                name: "n".into(),
                value: "v".into(),
            })
            .unwrap(),
            serde_json::json!({ "id": "i", "dictId": "d", "name": "n", "value": "v" })
        );
        assert_eq!(
            serde_json::to_value(FileDetailRow {
                id: "i".into(),
                name: "n".into(),
                mime_type: "m".into(),
                size: 42,
                creator: "c".into(),
                create_time: "t".into(),
            })
            .unwrap(),
            serde_json::json!({
                "id": "i", "name": "n", "mimeType": "m", "size": 42,
                "creator": "c", "createTime": "t"
            })
        );
        assert_eq!(
            serde_json::to_value(InvoiceDetailRow {
                id: "i".into(),
                number: "no".into(),
                date: "d".into(),
                amount: serde_json::Number::from(7),
                status: "s".into(),
                creator: "c".into(),
                create_time: "t".into(),
            })
            .unwrap(),
            serde_json::json!({
                "id": "i", "number": "no", "date": "d", "amount": 7,
                "status": "s", "creator": "c", "createTime": "t"
            })
        );
    }

    /// 契约二：17 个 handler 全部改用对应 DTO，且无残留手写**行映射**。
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

    /// 契约三：NULL/NaN 归一逐字段锁死——Option→""、f64 NaN→Number(0)。
    #[test]
    fn dto_contract_null_and_nan_semantics() {
        let file = function_body(LIB_SRC, "file_get");
        assert!(
            file.contains("m.creator.clone().unwrap_or_default()"),
            "creator 必须保留 NULL→\"\" 归一"
        );
        assert!(
            file.contains("m.create_time.map(|dt| dt.to_string()).unwrap_or_default()"),
            "createTime 必须保留 NULL→\"\" 归一"
        );
        let invoice = function_body(LIB_SRC, "invoice_get");
        assert!(
            invoice.contains("serde_json::Number::from_f64(m.amount)"),
            "amount 必须保留 from_f64"
        );
        assert!(
            invoice.contains("unwrap_or_else(|| serde_json::Number::from(0))"),
            "amount 必须保留 NaN→0 归一"
        );
        // 直接验证归一后的 JSON：NaN→0、None→""。
        let nan_amount =
            serde_json::Number::from_f64(f64::NAN).unwrap_or_else(|| serde_json::Number::from(0));
        let row = InvoiceDetailRow {
            id: "i".into(),
            number: "no".into(),
            date: "d".into(),
            amount: nan_amount,
            status: "s".into(),
            creator: String::new(),
            create_time: String::new(),
        };
        let json = serde_json::to_value(row).unwrap();
        assert_eq!(json["amount"], serde_json::json!(0));
        assert_eq!(json["creator"], serde_json::json!(""));
        assert_eq!(json["createTime"], serde_json::json!(""));
    }
}
