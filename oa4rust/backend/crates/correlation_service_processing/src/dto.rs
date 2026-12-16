// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 关联行 DTO：`list_correlations` / `get_correlation` 共用的六键行形状
//! `{id, personId, targetId, type, creator, createTime}`。
//!
//! 此前两处各自手写 `serde_json::Map::from_iter`，键名与列名靠人肉对齐；
//! 收敛到本 DTO 后由 serde 的 `rename_all = "camelCase"` 统一承载。

use deadpool_postgres::tokio_postgres::Row;
use serde::Serialize;

/// 一条身份关联记录。
///
/// `from_row` 严格复刻旧手写映射的 NULL 语义：
/// - `id` 用裸 `row.get`（旧代码如此，NULL 时 panic）——保持裸 get，不套 Option；
/// - 其余五列用 `row.get::<_, Option<String>>(..).unwrap_or_default()`（NULL → `""`）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CorrelationRow {
    pub id: String,
    pub person_id: String,
    pub target_id: String,
    #[serde(rename = "type")]
    pub r#type: String,
    pub creator: String,
    pub create_time: String,
}

impl CorrelationRow {
    pub(crate) fn from_row(row: &Row) -> Self {
        Self {
            id: row.get("id"),
            person_id: row
                .get::<_, Option<String>>("person_id")
                .unwrap_or_default(),
            target_id: row
                .get::<_, Option<String>>("target_id")
                .unwrap_or_default(),
            r#type: row.get::<_, Option<String>>("type").unwrap_or_default(),
            creator: row.get::<_, Option<String>>("creator").unwrap_or_default(),
            create_time: row
                .get::<_, Option<String>>("create_time")
                .unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod dto_contract_tests {
    use super::CorrelationRow;

    /// 抽取一段源码里 `row.get` / `row.get::<_, T>` 调用中的列名字面量（排序去重）。
    /// 只认 `.get` 前面紧贴 `row`，与 surface 的 contract 工具同规则。
    fn row_get_columns(body: &str) -> Vec<String> {
        let mut cols = Vec::new();
        let mut idx = 0usize;
        while let Some(i) = body[idx..].find(".get") {
            let at = idx + i;
            if !body[..at].trim_end().ends_with("row") {
                idx = at + 4;
                continue;
            }
            let rest = &body[at..];
            let Some(open) = rest.find('"') else {
                idx = at + 4;
                continue;
            };
            let tail = &rest[open + 1..];
            let Some(close) = tail.find('"') else {
                idx = at + open + 1;
                continue;
            };
            cols.push(tail[..close].to_string());
            idx = at + open + 1 + close + 1;
        }
        cols.sort();
        cols.dedup();
        cols
    }

    /// snake_case 列名 → legacy 驼峰键（与 surface contract::legacy_key 同规则：
    /// 去前导 `x`，下划线后首字母大写）。本族列名无 `x` 前缀。
    fn camel_key(alias: &str) -> String {
        let mut out = String::new();
        let mut upper_next = false;
        for c in alias.chars() {
            if c == '_' {
                upper_next = true;
                continue;
            }
            if upper_next {
                out.extend(c.to_uppercase());
                upper_next = false;
            } else {
                out.push(c);
            }
        }
        out
    }

    fn sorted(mut v: Vec<String>) -> Vec<String> {
        v.sort();
        v
    }

    /// 契约①：DTO 的 serde 键必须等于两个 handler 的 SELECT 投影（归一化后）。
    /// 从 `lib.rs` 源码抽取投影，若有人改 SELECT 而忘了改 DTO，本测试变红。
    #[test]
    fn dto_contract_serialized_keys_match_select_projection() {
        let src = include_str!("lib.rs");
        // list_correlations 与 get_correlation 使用同一条投影（raw string，源码里未转义）。
        let needle =
            "SELECT id, person_id, target_id, \"type\", creator, create_time FROM x_correlation";
        assert!(
            src.contains(needle),
            "lib.rs 里找不到期望的六列 SELECT 投影（可能被改动）"
        );
        let projection = &needle["SELECT ".len()..needle.len() - " FROM x_correlation".len()];
        let aliases: Vec<String> = projection
            .split(',')
            .map(|s| s.trim().trim_matches('"').to_string())
            .collect();
        let mut expected_keys: Vec<String> = aliases.iter().map(|a| camel_key(a)).collect();
        expected_keys.sort();

        let json = serde_json::to_value(CorrelationRow::default()).expect("DTO 必须可序列化");
        let obj = json.as_object().expect("DTO 必须序列化为对象");
        let mut dto_keys: Vec<String> = obj.keys().cloned().collect();
        dto_keys.sort();

        assert_eq!(
            dto_keys, expected_keys,
            "DTO serde 键与 SELECT 投影归一化键不一致"
        );
        // 额外钉住 legacy 驼峰字面量，防止 camel_key 规则本身漂移。
        for k in [
            "id",
            "personId",
            "targetId",
            "type",
            "creator",
            "createTime",
        ] {
            assert!(dto_keys.contains(&k.to_string()), "缺少 legacy 键 {k:?}");
        }
    }

    /// 契约②：`from_row` 实际读取的列必须与 DTO 的六个字段一一对应。
    /// 从 `dto.rs` 源码抽取 row.get 列名，防止多读/漏读列导致运行时 panic。
    #[test]
    fn dto_contract_from_row_columns_match_fields() {
        let src = include_str!("dto.rs");
        let start = src
            .find("fn from_row")
            .expect("找不到 CorrelationRow::from_row");
        // 只扫 from_row 函数体本身；截到 #[cfg(test)] 之前，避免把测试模块注释里的
        // `row.get` 字样与字符串字面量误当成列读取。
        let end = src[start..]
            .find("#[cfg(test)]")
            .map(|e| start + e)
            .unwrap_or(src.len());
        let cols = sorted(row_get_columns(&src[start..end]));
        let expected = sorted(vec![
            "id".to_string(),
            "person_id".to_string(),
            "target_id".to_string(),
            "type".to_string(),
            "creator".to_string(),
            "create_time".to_string(),
        ]);
        assert_eq!(cols, expected, "from_row 读取的列与 DTO 字段不一致");
    }

    /// 契约③：逐字段 NULL 语义。旧手写映射里除 `id` 外五列 `Option::unwrap_or_default()`
    /// 把 NULL 变成空串；`id` 用裸 get（NULL panic），但 DTO 里同样是 `String` 而非
    /// `Option<String>`。Default 全部输出 `""`，确保没有字段退化成 null。
    #[test]
    fn dto_contract_null_semantics_per_field() {
        // 回归保护：Option::None 序列化为 null，一旦字段回退成 Option 就会被下面的断言抓到。
        assert_eq!(
            serde_json::to_value(Option::<String>::None).expect("None 必须可序列化"),
            serde_json::json!(null)
        );
        let json = serde_json::to_value(CorrelationRow::default()).expect("DTO 必须可序列化");
        let obj = json.as_object().expect("DTO 必须序列化为对象");
        assert_eq!(obj.len(), 6, "DTO 必须恰好六个字段");
        for (k, val) in obj {
            assert_eq!(
                val,
                &serde_json::json!(""),
                "字段 {k:?} 的 NULL 语义不是空串（legacy 要求 NULL → \"\"，不得为 null）"
            );
        }
    }
}
