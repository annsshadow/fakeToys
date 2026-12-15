// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 契约测试共用工具：从 handler 源码抽取 SELECT 投影，并与 DTO 的序列化键逐字段比对。

use serde::Serialize;

/// 断言 DTO 的所有字符串字段在 NULL 时序列化为 `""` 而不是 `null`。
///
/// `Default` 正是 `from_row` 对 NULL 列的取值（`String::default()` == `unwrap_or_default(None)`）；
/// 任一字段若回退成 `Option<String>`，默认值就会变成 `None` 并在 JSON 里表现为 `null`，本断言即变红。
pub(crate) fn assert_legacy_null_semantics<T: Serialize + Default>(label: &str) {
    // 回归保护：serde 对 Option::None 的输出是 null。一旦某个字段回退成 Option<String>，
    // 下面的断言就会拿 null 与 "" 比较而变红。
    assert_eq!(
        serde_json::to_value(Option::<String>::None).expect("None 必须可序列化"),
        serde_json::json!(null),
        "回归保护：Option::None 必须序列化为 null"
    );
    let v = serde_json::to_value(T::default()).expect("DTO 必须可序列化为 JSON");
    let obj = v.as_object().expect("DTO 必须序列化为 JSON 对象");
    assert!(!obj.is_empty(), "{label}: DTO 不能没有字段");
    for (k, val) in obj {
        assert_eq!(
            val,
            &serde_json::json!(""),
            "{label}: 字段 {k:?} 的 NULL 语义不是空串（legacy 要求 NULL → \"\"，不得为 null）"
        );
    }
}

/// 序列化后的 JSON 键集合（即线上字段名）。
pub(crate) fn serialized_keys<T: Serialize>(value: &T) -> Vec<String> {
    let v = serde_json::to_value(value).expect("DTO 必须可序列化为 JSON 对象");
    let obj = v.as_object().expect("DTO 必须序列化为 JSON 对象");
    obj.keys().cloned().collect()
}

/// 截取 `fn_name` 的函数体（到下一个 `#[allow(non_snake_case)]` 属性行为止）。
///
/// 把 SELECT 的搜索范围限定在具体 handler 内，避免误取别的函数里的 SQL。
pub(crate) fn function_body<'a>(src: &'a str, fn_name: &str) -> &'a str {
    let needle = format!("async fn {fn_name}(");
    let s = src
        .find(&needle)
        .unwrap_or_else(|| panic!("源码中找不到函数 {fn_name}"));
    let rest = &src[s..];
    match rest.find("\n#[allow(non_snake_case)]") {
        Some(e) => &rest[..e],
        None => rest,
    }
}

/// 截取 `start` 之后、`end` 之前的 SELECT 投影，按顶层逗号切分并返回每列别名的原文。
///
/// 别名规则：有顶层 `AS` 取其后标识符；否则取表达式最后一个 token（如 `t.id`）。
/// 括号内（函数/子查询）、SQL 单引号字符串与双引号标识符内的逗号不切分。
pub(crate) fn select_aliases(src: &str, start: &str, end: &str) -> Vec<String> {
    let s = src
        .find(start)
        .unwrap_or_else(|| panic!("源码中找不到 SELECT 起点锚点 {start:?}"));
    let rest = &src[s + start.len()..];
    let e = rest
        .find(end)
        .unwrap_or_else(|| panic!("源码中找不到 SELECT 终点锚点 {end:?}"));
    let projection = &rest[..e];

    let mut items = Vec::new();
    let mut item_start = 0usize;
    let mut depth = 0i32;
    let mut in_single = false;
    let mut in_double = false;
    let mut prev = '\0';
    for (i, c) in projection.char_indices() {
        match c {
            '\'' if !in_double && prev != '\\' => in_single = !in_single,
            '"' if !in_single && prev != '\\' => in_double = !in_double,
            _ => {}
        }
        if !in_single && !in_double {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                ',' if depth == 0 => {
                    items.push(projection[item_start..i].trim().to_string());
                    item_start = i + 1;
                }
                _ => {}
            }
        }
        prev = c;
    }
    items.push(projection[item_start..].trim().to_string());

    items
        .into_iter()
        .filter(|item| !item.is_empty())
        .map(|item| item_alias(&item))
        .collect()
}

/// 取一列 SELECT 表达式的别名：优先顶层 `AS` 之后，否则最后一个 token。
fn item_alias(item: &str) -> String {
    if let Some(pos) = top_level_as(item) {
        return clean_ident(&item[pos + 4..]);
    }
    let last = item
        .split_whitespace()
        .last()
        .unwrap_or_else(|| panic!("空 SELECT 列"));
    clean_ident(last)
}

/// 找到表达式顶层（括号深度 0）最后一个 ` AS ` 的位置（大小写不敏感）。
fn top_level_as(item: &str) -> Option<usize> {
    let bytes = item.as_bytes();
    let mut depth = 0i32;
    let mut found = None;
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b' ' if depth == 0 && i + 3 < bytes.len() => {
                let candidate = &item[i..i + 4];
                if candidate.eq_ignore_ascii_case(" AS ") {
                    found = Some(i);
                    i += 4;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    found
}

/// 清理 SQL 别名原文：去掉 Rust 转义反斜杠、SQL 双引号、表前缀与尾部 cast。
fn clean_ident(raw: &str) -> String {
    let s = raw.trim().replace('\\', "");
    let s = s.trim_matches('"');
    let s = s.rsplit('.').next().unwrap_or(s);
    let s = s.split("::").next().unwrap_or(s);
    s.trim().to_string()
}

/// 把 SELECT 别名归一化为 legacy 驼峰键：去前导 `x`，snake_case 转 camelCase。
pub(crate) fn legacy_key(alias: &str) -> String {
    let mut s = alias.trim().to_string();
    if s.len() > 1 && s.starts_with('x') {
        s = s[1..].to_string();
    }
    let mut out = String::new();
    let mut upper_next = false;
    for c in s.chars() {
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

/// 逐字段断言 DTO 序列化键与 SELECT 归一化别名一一对应；`aux` 是已知的辅助别名
/// （例如为 DTO 字段提供 fallback 的 `pp_*` 列，不直接出现在响应里）。
pub(crate) fn assert_fields_match_aliases(fields: &[String], aliases: &[String], aux: &[&str]) {
    let mut keys: Vec<String> = aliases
        .iter()
        .map(|a| legacy_key(a))
        .filter(|k| !aux.contains(&k.as_str()))
        .collect();
    keys.sort();
    keys.dedup();

    let mut fields_sorted = fields.to_vec();
    fields_sorted.sort();

    for f in &fields_sorted {
        assert!(
            keys.contains(f),
            "DTO 字段 {f:?} 在 SELECT 投影中找不到对应别名；SELECT 归一化别名 = {keys:?}"
        );
    }
    for k in &keys {
        assert!(
            fields_sorted.contains(k),
            "SELECT 别名 {k:?} 未被 DTO 字段覆盖；DTO 字段 = {fields_sorted:?}"
        );
    }
    assert_eq!(
        fields_sorted.len(),
        keys.len(),
        "DTO 字段数与 SELECT 别名数不一致：{fields_sorted:?} vs {keys:?}"
    );
}
