// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! DTO 契约测试的共用工具（仅测试）。
//!
//! 本 crate 的行映射都来自 SeaORM `Model`，没有 SELECT 字面量，因此公共口径是：
//! serde 键 == 键常量、`from_model` 读的模型字段 == DTO 字段、
//! DTO 字段 == 实体业务列（排除 WHERE-only 的 `deleted_at`）、每处 handler 恰 1 次且接收者正确。
#![allow(dead_code)] // 各 DTO 的测试按需取用

use std::collections::BTreeSet;

/// 截取 `handlers/*.rs` 里的单个函数（到下一个 `pub async fn` 或文件尾）。
pub(crate) fn handler_body<'a>(src: &'a str, name: &str) -> &'a str {
    let needle = format!("async fn {name}(");
    let start = src
        .find(&needle)
        .unwrap_or_else(|| panic!("源码中找不到函数 {name}"));
    let rest = &src[start..];
    let end = rest[1..]
        .find("\npub async fn ")
        .map(|i| i + 1)
        .unwrap_or(rest.len());
    &rest[..end]
}

/// 序列化后的 JSON 键集合。
pub(crate) fn json_keys<T: serde::Serialize>(value: &T) -> BTreeSet<String> {
    serde_json::to_value(value)
        .expect("值必须可序列化")
        .as_object()
        .expect("必须是 JSON 对象")
        .keys()
        .cloned()
        .collect()
}

pub(crate) fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// `from_model` 函数体里读到的模型字段。
///
/// 以签名里的接收者名为准（`fn from_model(m: &Model)` → `m.`），而不是只认 `.clone()`：
/// `validated: m.validated`、`length: m.length.unwrap_or(0)` 这类读法同样要计入。
pub(crate) fn from_model_fields(dto_src: &str) -> BTreeSet<String> {
    let impl_src = &dto_src[..dto_src.find("#[cfg(test)]").unwrap_or(dto_src.len())];
    let from = &impl_src[impl_src.find("fn from_model(").expect("找不到 from_model")..];
    let recv = from
        .strip_prefix("fn from_model(")
        .and_then(|rest| rest.split(':').next())
        .map(str::trim)
        .unwrap_or("m");
    let pat = format!("{recv}.");
    let mut out = BTreeSet::new();
    let mut rest = from;
    while let Some(i) = rest.find(&pat) {
        let tail = &rest[i + pat.len()..];
        let name: String = tail
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() {
            out.insert(name);
        }
        rest = tail;
    }
    out
}
/// 实体里的业务列（`pub <col>: <type>`，排除 `deleted_at`）。
pub(crate) fn entity_columns(entity_src: &str) -> BTreeSet<String> {
    entity_src
        .lines()
        .filter_map(|l| l.trim().strip_prefix("pub "))
        .filter_map(|rest| rest.split_once(':'))
        .map(|(name, _)| name.trim().to_string())
        .filter(|c| c != "deleted_at")
        .collect()
}

/// 每个 handler 恰好一次 `<dto>::from_model(<recv>)`。
pub(crate) fn assert_one_from_model_per_handler(
    handler_src: &str,
    funcs: &[(&str, &str)],
    dto: &str,
) {
    for (name, recv) in funcs {
        let body = handler_body(handler_src, name);
        let needle = format!("{dto}::from_model({recv})");
        assert_eq!(
            body.matches(&needle).count(),
            1,
            "{name}: 必须恰好调用 1 次 {needle}"
        );
    }
}
