// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! control DTO 契约测试的共用小工具。
#![allow(dead_code)]

use serde::Serialize;

/// 序列化后的 JSON 键集合（即线上字段名）。
pub(crate) fn serialized_keys<T: Serialize>(value: &T) -> Vec<String> {
    let v = serde_json::to_value(value).expect("DTO 必须可序列化为 JSON 对象");
    let obj = v.as_object().expect("DTO 必须序列化为 JSON 对象");
    obj.keys().cloned().collect()
}

/// 取出 `row.get` 系列调用里的列名字面量（已排序去重）。
pub(crate) fn row_get_columns(body: &str) -> Vec<String> {
    let mut cols = Vec::new();
    let mut idx = 0;
    while let Some(i) = body[idx..].find(".get") {
        let at = idx + i;
        if !body[..at].trim_end().ends_with("row") {
            idx = at + 4;
            continue;
        }
        let rest = &body[at..];
        let open = rest.find('"').expect("row.get 必须带列名字面量");
        let tail = &rest[open + 1..];
        let close = tail.find('"').expect("列名字面量必须闭合");
        cols.push(tail[..close].to_string());
        idx = at + open + 1 + close + 1;
    }
    cols.sort();
    cols.dedup();
    cols
}
