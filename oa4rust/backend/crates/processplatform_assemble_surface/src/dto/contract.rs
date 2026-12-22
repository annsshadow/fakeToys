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

/// 扫描源码里所有窄三键投影（`SELECT xid, "xcreateTime", "xupdateTime" FROM`），
/// 返回每个 SELECT 的别名集合。Rust 源码文本里双引号带 `\"` 转义，此处按原文匹配。
///
/// 与 `select_aliases` 共用同一套顶层逗号切分与别名清理规则，但不依赖固定锚点，
/// 可一次覆盖整份源码里的所有窄投影；配合数量断言可防止漏收窄/回退成宽投影。
pub(crate) fn narrow_select_alias_sets(src: &str) -> Vec<Vec<String>> {
    let needle = "SELECT xid, \\\"xcreateTime\\\", \\\"xupdateTime\\\" FROM";
    let mut out = Vec::new();
    let mut idx = 0usize;
    while let Some(rel) = src[idx..].find(needle) {
        let select_at = idx + rel;
        let proj_at = select_at + "SELECT ".len();
        // needle 以 " FROM" 结尾，投影必须切在 FROM 之前，否则尾项会把 FROM 吃掉。
        let from_at = select_at + needle.len() - " FROM".len();
        let projection = &src[proj_at..from_at];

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
        out.push(
            items
                .into_iter()
                .filter(|item| !item.is_empty())
                .map(|item| item_alias(&item))
                .collect(),
        );
        idx = from_at;
    }
    out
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
                // `item.get` 而不是 `&item[i..i + 4]`：投影里可能有中文（如 CASE 的
                // '起始环节'），按字节切片会切在多字节字符中间而 panic。
                if let Some(candidate) = item.get(i..i + 4) {
                    if candidate.eq_ignore_ascii_case(" AS ") {
                        found = Some(i);
                        i += 4;
                        continue;
                    }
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

/// 反转义一段 Rust 普通字符串字面量的内容：`\"`、`\\`、`\n`、`\t` 与行尾续行
/// （反斜杠 + 换行 + 下一行前导空白）。仓库里的列名常量正是用续行跨行书写。
fn unescape_rust_string(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('\n') => {
                while matches!(chars.peek(), Some(' ') | Some('\t')) {
                    chars.next();
                }
            }
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

/// 取出一个 `&str` 常量（形如 `const NAME: &str = "a, b, \"c\"";`）的完整内容，
/// 按顶层逗号切分并去掉每项两端的空白与引号。
fn const_string_items(src: &str) -> Vec<String> {
    let open = src.find('"').expect("常量必须有字符串字面量");
    let close = src.rfind('"').expect("常量字符串必须闭合");
    unescape_rust_string(&src[open + 1..close])
        .split(',')
        .map(|s| s.trim().trim_matches('"').trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// 取出 `u2_s(row, "col")` 形式的列名（已排序去重）。
fn u2_s_columns(body: &str) -> Vec<String> {
    let needle = "u2_s(row, \"";
    let mut cols = Vec::new();
    let mut idx = 0;
    while let Some(i) = body[idx..].find(needle) {
        let at = idx + i + needle.len();
        let close = body[at..].find('"').expect("列名字面量必须闭合");
        cols.push(body[at..at + close].to_string());
        idx = at + close + 1;
    }
    cols.sort();
    cols.dedup();
    cols
}

/// 取出 legacy 构造器里 `("key".to_string(), ...)` 形式的 JSON 键（已排序去重）。
///
/// 只认紧跟着 `.to_string()` 的字符串字面量：
/// `row.get::<_, Option<i64>>("xlength")` 这类列名不是 JSON 键。
fn json_map_keys(body: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut idx = 0;
    while let Some(i) = body[idx..].find("\".to_string()") {
        let at = idx + i;
        let open = body[..at].rfind('"').expect("键字面量必须有开引号");
        keys.push(body[open + 1..at].to_string());
        idx = at + "\".to_string()".len();
    }
    keys.sort();
    keys.dedup();
    keys
}

/// 取出 `row.get` 系列调用里的列名字面量（已排序去重）。
///
/// `row.get("id")`、`row.get::<_, Option<String>>("xworkCompleted")` 都算；
/// 用于 handler 里同时含有大段 SQL 字符串时，只比较真正读的列，而不是整条 SQL。
/// `.get` 与 `row` 之间允许换行（rustfmt 会把长调用拆成两行）。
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

/// 附件行 DTO：`u2_att_json` 的 JSON 键、`from_row` 的列、`U2_ATT_COLS` 三者互相对齐。
///
/// 附件族 8 个端点共用同一行形状，任何一侧漂移都会让前端静默 undefined 或读错列。
#[test]
fn dto_contract_attachment() {
    use crate::dto::attachment::AttachmentRow;

    let support = include_str!("../u2_support.rs");
    let start = support
        .find("pub(crate) fn u2_att_json(")
        .expect("找不到 u2_att_json");
    let rest = &support[start..];
    let end = rest
        .find("\npub(crate) async fn")
        .expect("找不到 u2_att_json 的结束位置");
    let body = &rest[..end];

    let legacy_keys = json_map_keys(body);

    let mut dto_keys = serialized_keys(&AttachmentRow::default());
    dto_keys.sort();
    assert_eq!(
        legacy_keys, dto_keys,
        "u2_att_json 的键必须与 AttachmentRow 的 serde 键完全一致"
    );
    for k in [
        "type",
        "workCompleted",
        "lastUpdatePerson",
        "createTime",
        "updateTime",
    ] {
        assert!(
            dto_keys.contains(&k.to_string()),
            "缺少 legacy 驼峰键 {k:?}"
        );
    }

    // from_row 读的列必须在 U2_ATT_COLS 里（否则运行时 row.get 直接 panic）。
    let cols_start = support
        .find("pub(crate) const U2_ATT_COLS")
        .expect("找不到 U2_ATT_COLS");
    let cols_end = support[cols_start..]
        .find(';')
        .expect("U2_ATT_COLS 必须以分号结束")
        + cols_start;
    // U2_ATT_COLS 是跨行续行的字符串，列名本身还带转义引号（\"xid\"），
    // 必须按 Rust 字符串反转义后再切分，不能直接找成对引号。
    let mut cols = const_string_items(&support[cols_start..cols_end]);
    cols.sort();
    cols.dedup();

    let dto_src = include_str!("attachment.rs");
    let mut from_cols: Vec<String> =
        row_get_columns(&dto_src[dto_src.find("fn from_row").expect("找不到 from_row")..]);
    from_cols.sort();
    from_cols.dedup();
    assert_eq!(
        from_cols, cols,
        "from_row 读的列必须与 U2_ATT_COLS 完全一致"
    );

    // 可空列：legacy 是 null（不是空串），DTO 必须保持。
    let v = serde_json::to_value(AttachmentRow::default()).expect("DTO 必须可序列化");
    for (k, val) in v.as_object().expect("必须是对象") {
        assert_eq!(
            val,
            &serde_json::json!(null),
            "字段 {k:?} 的 NULL 语义不是 null（legacy u2_s 要求 null，不得为空串）"
        );
    }

    // 非空值：长度是数字、布尔是布尔，不被字符串化。
    let sample = AttachmentRow {
        id: Some("a".to_string()),
        length: Some(3),
        completed: Some(true),
        ..AttachmentRow::default()
    };
    let sv = serde_json::to_value(sample).expect("DTO 必须可序列化");
    assert_eq!(sv["id"], serde_json::json!("a"));
    assert_eq!(sv["length"], serde_json::json!(3));
    assert_eq!(sv["completed"], serde_json::json!(true));
}

/// 快照行 DTO：`u2_snap_json` 的 JSON 键与列必须与 `SnapRow` 对齐。
///
/// 快照族有 9 个端点共用同一行形状，键漂移同样只会让前端静默取到 undefined。
#[test]
fn dto_contract_snap() {
    use crate::dto::snap::SnapRow;

    let support = include_str!("../u2_support.rs");
    let start = support
        .find("pub(crate) fn u2_snap_json(")
        .expect("找不到 u2_snap_json");
    let rest = &support[start..];
    let end = rest
        .find("\npub(crate) async fn")
        .expect("找不到 u2_snap_json 的结束位置");
    let body = &rest[..end];

    let mut dto_keys = serialized_keys(&SnapRow::default());
    dto_keys.sort();
    assert_eq!(
        json_map_keys(body),
        dto_keys,
        "u2_snap_json 的键必须与 SnapRow 的 serde 键完全一致"
    );
    for k in [
        "type",
        "workCompleted",
        "applicationName",
        "processName",
        "creatorPerson",
        "activityName",
        "createTime",
        "updateTime",
    ] {
        assert!(
            dto_keys.contains(&k.to_string()),
            "缺少 legacy 驼峰键 {k:?}"
        );
    }

    // u2_snap_json 里同时有 JSON 键和列名字面量，只取 u2_s(row, "列") 的列。
    let mut cols = u2_s_columns(body);
    cols.sort();
    cols.dedup();
    let dto_src = include_str!("snap.rs");
    let mut from_cols =
        row_get_columns(&dto_src[dto_src.find("fn from_row").expect("找不到 from_row")..]);
    from_cols.sort();
    from_cols.dedup();
    assert_eq!(
        from_cols, cols,
        "from_row 读的列必须与 u2_snap_json 读的列完全一致"
    );

    let v = serde_json::to_value(SnapRow::default()).expect("DTO 必须可序列化");
    for (k, val) in v.as_object().expect("必须是对象") {
        assert_eq!(
            val,
            &serde_json::json!(null),
            "字段 {k:?} 的 NULL 语义不是 null（legacy u2_s 要求 null，不得为空串）"
        );
    }
}

/// process_manager_list：8 键行 DTO 与 legacy 映射同源。
#[test]
fn dto_contract_process_manager() {
    use crate::dto::process_manager::ProcessManagerRow;

    let src = include_str!("../process.rs");
    let start = src
        .find("pub async fn process_manager_list(")
        .expect("找不到 process_manager_list");
    let rest = &src[start..];
    let end = rest
        .find("\n#[allow(non_snake_case)]")
        .expect("找不到 process_manager_list 的结束位置");
    let body = &rest[..end];

    let dto_keys = serialized_keys(&ProcessManagerRow::default());
    // 该端点已直接返回 DTO，不再有手写键映射：改为核对 SELECT 投影别名。
    let aliases = select_aliases(body, "SELECT ", " FROM x_process_definition");
    assert_fields_match_aliases(&dto_keys, &aliases, &[]);

    let dto_src = include_str!("process_manager.rs");
    let from_row = &dto_src[dto_src.find("fn from_row").expect("找不到 from_row")..];
    let mut from_cols = row_get_columns(from_row);
    from_cols.sort();
    from_cols.dedup();
    let mut select_cols = select_aliases(body, "SELECT ", " FROM x_process_definition");
    select_cols.sort();
    select_cols.dedup();
    assert_eq!(
        from_cols, select_cols,
        "from_row 读的列必须与 SELECT 投影别名完全一致"
    );

    // legacy 对所有可空列用 unwrap_or_default ⇒ 空串；id/name 也是非空列。
    let v = serde_json::to_value(ProcessManagerRow::default()).expect("DTO 必须可序列化");
    for (k, val) in v.as_object().expect("必须是对象") {
        assert_eq!(
            val,
            &serde_json::json!(""),
            "字段 {k:?} 的 NULL 语义不是 legacy 的空串"
        );
    }
}

/// t930：work_u2_v3_retract 的两条 SELECT 里，xid / id 从不进入响应或后续逻辑。
/// 第一条只 `get::<_, "xjob">`，第二条仅作存在性检查（`tc.is_none()`）。
/// 钉住这两列不再出现在投影里，注入反证应在此变红。
#[test]
fn dto_contract_retract_unused_projection_columns_are_gone() {
    let body = function_body(include_str!("../work.rs"), "work_u2_v3_retract");
    // 源码文本里双引号是转义的 \"，用 raw string 逐字匹配源码而非求值后的字符串。
    assert!(
        !body.contains(r#"SELECT xid, xjob FROM \"pp_c_task\""#),
        "任务查询只消费 xjob，xid 投影已收敛，不得回退"
    );
    assert!(
        body.contains(r#"SELECT xjob FROM \"pp_c_task\" WHERE xid = ANY($1)"#),
        "任务查询必须保留按 xid 过滤 + 投影 xjob 的语义"
    );
    assert!(
        !body.contains(r#"SELECT id FROM \"pp_c_taskcompleted\""#),
        "已办存在性检查用 SELECT 1，id 投影已收敛，不得回退"
    );
}
