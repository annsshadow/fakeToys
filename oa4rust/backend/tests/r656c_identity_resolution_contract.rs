// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! r656c：身份解析不得跨列 OR 混用（t188 ⑤ / t180 E1 / t246 ②③）。
//!
//! `auth_person.id` 与 `auth_person.unique_id` 是两列独立唯一键，值可碰撞；
//! 任何 `unique_id = $N OR id = $N`（含反序、夹 name、多行、cast、COALESCE、IN、
//! 字符串拼接）的写法都会把碰撞者当成被撞者。统一口径：`shared_db::identity`
//! （unique_id 优先、歧义 fail-closed）。
//!
//! t246 起扫描的是「SQL 字符串字面量」而非单行代码：注释与普通 Rust 代码不参与，
//! 多行 SQL 按一个逻辑片段分析；范围覆盖 crates/、src/、tests/。

use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries =
        std::fs::read_dir(dir).unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

fn sources() -> Vec<(PathBuf, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in ["crates", "src", "tests"] {
        let dir = root.join(dir);
        if dir.is_dir() {
            rust_files(&dir, &mut files);
        }
    }
    assert!(
        files.len() > 100,
        "expected the full crate tree, got {}",
        files.len()
    );
    files
        .into_iter()
        .map(|path| {
            let src = std::fs::read_to_string(&path).expect("read source");
            (path, src)
        })
        .collect()
}

/// 去掉 `//`/`/* */` 注释与字符串/字符字面量，只留可执行代码。
/// 用于 ①「语义判据」：注释或字符串里写到的 helper 名不算真的调用。
fn code_only(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        }
        if c == '"' {
            i += 1;
            while i < chars.len() {
                match chars[i] {
                    '\\' => i += 2,
                    '"' => {
                        i += 1;
                        break;
                    }
                    _ => i += 1,
                }
            }
            continue;
        }
        if c == 'r' && (chars.get(i + 1) == Some(&'"') || chars.get(i + 1) == Some(&'#')) {
            let mut j = i + 1;
            let mut hashes = 0;
            while chars.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if chars.get(j) == Some(&'"') {
                j += 1;
                while j < chars.len() {
                    if chars[j] == '"' && (0..hashes).all(|k| chars.get(j + 1 + k) == Some(&'#')) {
                        j += 1 + hashes;
                        break;
                    }
                    j += 1;
                }
                i = j;
                continue;
            }
        }
        if c == '\'' {
            if chars.get(i + 2) == Some(&'\'') {
                i += 3;
                continue;
            }
            if chars.get(i + 1) == Some(&'\\') {
                let mut j = i + 2;
                while j < chars.len() && chars[j] != '\'' {
                    j += 1;
                }
                i = j + 1;
                continue;
            }
            // 生命周期标记（'a）是代码，保留。
        }
        out.push(c);
        i += 1;
    }
    out
}

/// 真正调用统一身份 helper：名字后必须紧跟 `(`，且出现在代码（非注释/字符串）里。
fn calls_identity_helper(src: &str, helper: &str) -> bool {
    let code = code_only(src);
    code.contains(&format!("{helper}("))
}

/// 抽取 Rust 源码里的每个字符串字面量（含普通串、raw 串、跨行续行），
/// 返回 (起始行号, 内容)。
fn sql_segments(src: &str) -> Vec<(usize, String)> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    let mut line = 1;
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < chars.len() {
                if chars[i] == '\n' {
                    line += 1;
                }
                if chars[i] == '*' && chars[i + 1] == '/' {
                    i += 2;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if c == 'r' && (chars.get(i + 1) == Some(&'"') || chars.get(i + 1) == Some(&'#')) {
            let mut j = i + 1;
            let mut hashes = 0;
            while chars.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if chars.get(j) == Some(&'"') {
                j += 1;
                let start_line = line;
                let mut content = String::new();
                while j < chars.len() {
                    if chars[j] == '\n' {
                        line += 1;
                    }
                    if chars[j] == '"' && (0..hashes).all(|k| chars.get(j + 1 + k) == Some(&'#')) {
                        j += 1 + hashes;
                        break;
                    }
                    content.push(chars[j]);
                    j += 1;
                }
                out.push((start_line, content));
                i = j;
                continue;
            }
        }
        if c == '"' {
            let start_line = line;
            let mut content = String::new();
            i += 1;
            while i < chars.len() {
                let n = chars[i];
                if n == '\\' {
                    if let Some(next) = chars.get(i + 1) {
                        if *next == '\n' {
                            line += 1;
                        } else {
                            content.push(*next);
                        }
                        i += 2;
                        continue;
                    }
                    i += 1;
                    continue;
                }
                if n == '"' {
                    i += 1;
                    break;
                }
                if n == '\n' {
                    line += 1;
                }
                content.push(n);
                i += 1;
            }
            out.push((start_line, content));
            continue;
        }
        i += 1;
    }
    out
}

/// SQL 词法：小写化标识符，保留占位符（$N / {…} / ?）、字符串字面量与操作符。
fn sql_tokens(sql: &str) -> Vec<String> {
    let chars: Vec<char> = sql.chars().collect();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '-' && chars.get(i + 1) == Some(&'-') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '\'' {
            let mut s = String::from("'");
            i += 1;
            while i < chars.len() {
                let n = chars[i];
                i += 1;
                if n == '\'' {
                    break;
                }
                s.push(n);
            }
            s.push('\'');
            toks.push(s);
            continue;
        }
        if c == '$' {
            let mut s = String::from("$");
            i += 1;
            while i < chars.len() && chars[i].is_ascii_digit() {
                s.push(chars[i]);
                i += 1;
            }
            toks.push(s);
            continue;
        }
        if c == '{' {
            let mut s = String::from("{");
            i += 1;
            while i < chars.len() {
                let n = chars[i];
                i += 1;
                s.push(n);
                if n == '}' {
                    break;
                }
            }
            toks.push(s);
            continue;
        }
        if c == ':' && chars.get(i + 1) == Some(&':') {
            toks.push("::".into());
            i += 2;
            continue;
        }
        if c == '|' && chars.get(i + 1) == Some(&'|') {
            toks.push("||".into());
            i += 2;
            continue;
        }
        if c.is_alphanumeric() || c == '_' || c == '.' || c == '?' {
            let mut s = String::new();
            while i < chars.len()
                && (chars[i].is_alphanumeric()
                    || chars[i] == '_'
                    || chars[i] == '.'
                    || chars[i] == '?')
            {
                s.push(chars[i]);
                i += 1;
            }
            toks.push(s.to_lowercase());
            continue;
        }
        toks.push(c.to_string());
        i += 1;
    }
    toks
}

/// 列引用：完整标识符 `id`（`p.id` 也认；`parent_id`/`unique_id` 里的 id 不算）。
fn is_column(token: &str, column: &str) -> bool {
    token == column || token.ends_with(&format!(".{column}"))
}

/// RHS 里参与身份比较的 token：占位符、字符串、标识符；去掉 cast/coalesce/空白等噪声。
fn identity_tokens(rhs: &[String]) -> Vec<String> {
    const NOISE: &[&str] = &[
        "(", ")", ",", "cast", "as", "text", "coalesce", "trim", "lower", "upper", "::", "||",
        "true", "false", "null", "''", "' '", "?", "??",
    ];
    rhs.iter()
        .filter(|t| !NOISE.contains(&t.as_str()))
        .cloned()
        .collect()
}

/// 收集一个比较原子的 RHS：`= expr` 或 `in (expr…)`，在深度 0 的 AND/OR/右括号处停止。
fn rhs_of(tokens: &[String], start: usize) -> (usize, Vec<String>) {
    let mut depth = 0i32;
    let mut rhs = Vec::new();
    let mut j = start;
    while j < tokens.len() {
        let t = tokens[j].as_str();
        match t {
            "(" => depth += 1,
            ")" => {
                if depth == 0 {
                    break;
                }
                depth -= 1;
            }
            "and" | "or" if depth == 0 => break,
            _ => {}
        }
        rhs.push(tokens[j].clone());
        j += 1;
    }
    (j, rhs)
}

/// 一个 SQL 片段里是否存在「同一表达式同时与 unique_id 和 id 做 OR 比较」。
fn cross_column_or_segment(sql: &str) -> bool {
    let tokens = sql_tokens(sql);
    // (列, 列 token 下标, RHS 起, RHS 止, RHS 身份 token)
    let mut atoms: Vec<(&str, usize, usize, usize, Vec<String>)> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let column = if is_column(&tokens[i], "unique_id") {
            Some("unique_id")
        } else if is_column(&tokens[i], "id") {
            Some("id")
        } else {
            None
        };
        let Some(column) = column else {
            i += 1;
            continue;
        };
        // 向前找比较符；遇到 AND/OR/其他比较符则说明这个列不是比较左值。
        let mut j = i + 1;
        let mut cmp = None;
        while j < tokens.len() {
            match tokens[j].as_str() {
                "=" => {
                    cmp = Some(j);
                    break;
                }
                "in" => {
                    cmp = Some(j);
                    break;
                }
                "and" | "or" | "<" | ">" | "!" | "is" | "not" | "like" | "<=" | ">=" | "<>" => {
                    break;
                }
                _ => j += 1,
            }
        }
        let Some(cmp) = cmp else {
            i += 1;
            continue;
        };
        let (end, rhs) = if tokens[cmp] == "in" {
            // IN (…) / IN ($1, $2)：取括号内全部 token。
            let mut k = cmp + 1;
            while k < tokens.len() && tokens[k] != "(" {
                k += 1;
            }
            let mut depth = 0i32;
            let mut inner = Vec::new();
            while k < tokens.len() {
                match tokens[k].as_str() {
                    "(" => depth += 1,
                    ")" => {
                        depth -= 1;
                        if depth == 0 {
                            k += 1;
                            break;
                        }
                    }
                    _ => {}
                }
                if depth >= 1 && tokens[k] != "(" {
                    inner.push(tokens[k].clone());
                }
                k += 1;
            }
            (k, inner)
        } else {
            rhs_of(&tokens, cmp + 1)
        };
        atoms.push((column, i, cmp + 1, end, identity_tokens(&rhs)));
        i = end.max(i + 1);
    }
    for (col_a, start_a, _, end_a, rhs_a) in &atoms {
        for (col_b, start_b, _, _, rhs_b) in &atoms {
            if col_a == col_b || start_a >= start_b {
                continue;
            }
            if !rhs_a.iter().any(|t| rhs_b.contains(t)) {
                continue;
            }
            let between = &tokens[*end_a..*start_b];
            if between.iter().any(|t| t == "or") {
                return true;
            }
        }
    }
    false
}

/// 本守卫文件自身：含变异反证片段与「AdminCache」字样，扫描时自我豁免。
const SELF: &str = "tests/r656c_identity_resolution_contract.rs";

fn is_self(path: &Path) -> bool {
    path.to_string_lossy().replace('\\', "/").ends_with(SELF)
}

/// 已知例外：路径后缀、冻结命中数、理由。
/// 计数必须完全相等：新增例外或修掉旧例外都会失败，强制更新本表并留痕。
const CROSS_COLUMN_WHITELIST: &[(&str, usize, &str)] = &[(
    "crates/control/src/person.rs",
    1,
    "person_flag_clause 仍用 id/unique_id/name 跨列 OR 解析 flag；属 t185 身份矩阵已知遗留，修复会改管理端解析语义，需独立任务，不在守卫任务里改业务逻辑",
)];

#[test]
fn identity_resolution_has_no_cross_column_or() {
    let mut hits: Vec<(String, String)> = Vec::new();
    for (path, src) in sources() {
        let rel = path.to_string_lossy().replace('\\', "/");
        if is_self(&path) {
            continue;
        }
        for (line, segment) in sql_segments(&src) {
            if cross_column_or_segment(&segment) {
                hits.push((rel.clone(), format!("{}:{line}: {}", rel, segment.trim())));
            }
        }
    }
    let mut unexpected = Vec::new();
    for (rel, hit) in &hits {
        let allowed = CROSS_COLUMN_WHITELIST
            .iter()
            .find(|(suffix, _, _)| rel.ends_with(suffix))
            .map(|(_, count, _)| *count)
            .unwrap_or(0);
        let actual = hits.iter().filter(|(r, _)| r == rel).count();
        if actual > allowed {
            unexpected.push(hit.clone());
        }
    }
    for (suffix, frozen, reason) in CROSS_COLUMN_WHITELIST {
        let actual = hits.iter().filter(|(r, _)| r.ends_with(suffix)).count();
        assert_eq!(
            actual, *frozen,
            "白名单计数漂移：{suffix} 冻结 {frozen} 实际 {actual}（{reason}）；请同步更新 CROSS_COLUMN_WHITELIST"
        );
    }
    assert!(
        unexpected.is_empty(),
        "cross-column OR between unique_id and id must go through shared_db::identity; found {} unexpected:\n{}",
        unexpected.len(),
        unexpected.join("\n")
    );
}

/// ③ 变异反证：每种绕过写法都必须被识别为跨列 OR。
#[test]
fn cross_column_or_bypass_variants_are_flagged() {
    let variants = [
        "SELECT * FROM auth_person p WHERE p.unique_id = $1 OR p.id = $1",
        "SELECT * FROM auth_person p WHERE p.unique_id = $1\n    OR p.id = $1",
        "select * from auth_person p where p.unique_id = $1 or p.id = $1",
        "SELECT * FROM p WHERE p.unique_id = CAST($1 AS TEXT) OR p.id = $1::text",
        "SELECT * FROM p WHERE COALESCE(p.unique_id, '') = COALESCE($1, '') OR COALESCE(p.id, '') = COALESCE($1, '')",
        "SELECT * FROM p WHERE p.unique_id IN ($1) OR p.id IN ($1, $2)",
        "SELECT * FROM p WHERE p.unique_id = 'p_' || $1 OR p.id = $1",
        "SELECT * FROM p WHERE p.id = $1 OR p.unique_id = $1",
        "SELECT * FROM p WHERE (p.unique_id = $1) OR (p.id = $1)",
    ];
    for sql in variants {
        assert!(cross_column_or_segment(sql), "must flag bypass: {sql}");
    }
}

/// ③ 正常代码必须绿：不同占位符、AND、无关列、不同字段都不算。
#[test]
fn cross_column_or_normal_code_stays_green() {
    let normal = [
        "SELECT * FROM p WHERE p.unique_id = $1 AND p.id = $2",
        "SELECT * FROM p WHERE p.id = $1",
        "SELECT * FROM p WHERE p.unique_id = $1 OR p.name = $1",
        "SELECT * FROM p WHERE p.id = $1 OR p.parent_id = $1",
        "SELECT * FROM p WHERE p.unique_id = $1 OR p.id = $2",
        "SELECT * FROM p WHERE p.unique_id <> $1 OR p.id <> $1",
        "SELECT * FROM p WHERE p.unique_id = $1 OR p.id IS NULL",
    ];
    for sql in normal {
        assert!(!cross_column_or_segment(sql), "must not flag: {sql}");
    }
}

/// ① 语义判据：注释/字符串里的 helper 名不算调用。
#[test]
fn identity_helper_must_be_called_not_mentioned() {
    assert!(calls_identity_helper(
        "let q = shared::identity::caller_id_is(\"p\", \"$1\");",
        "shared::identity::caller_id_is"
    ));
    assert!(!calls_identity_helper(
        "// 旧代码曾用 shared::identity::caller_id_is($1)\nlet x = 1;",
        "shared::identity::caller_id_is"
    ));
    assert!(!calls_identity_helper(
        "let doc = \"shared::identity::caller_id_is($1)\";",
        "shared::identity::caller_id_is"
    ));
}

/// t185 ① / t188 ④：AdminCache 以原始会话串为 key 且无 TTL/失效路径；删除后全仓 0 命中。
#[test]
fn admin_cache_is_not_keyed_by_raw_session_string() {
    let hits: Vec<String> = sources()
        .into_iter()
        .filter(|(path, src)| !is_self(path) && src.contains("AdminCache"))
        .map(|(path, _)| path.display().to_string())
        .collect();
    assert!(
        hits.is_empty(),
        "AdminCache must be removed (or keyed by resolved person_id with TTL); found in: {hits:?}"
    );
}

/// t244 / t246 ①：t178 遗留的 6 处副本必须真正调用 shared_db::identity，不得回退到跨列 OR。
///
/// 判据是代码（去注释、去字符串）里的真实调用点，而不是散文里出现的字符串；
/// 碰撞行为由 shared_db::identity 的解析与真库用例统一证明。
#[test]
fn six_legacy_sites_use_shared_identity() {
    const SITES: &[(&str, &str)] = &[
        (
            "crates/organization_core_entity/src/lib.rs",
            "shared::identity::caller_id_is",
        ),
        (
            "crates/organization_assemble_control/src/u2_helpers.rs",
            "shared::identity::caller_id_is",
        ),
        (
            "crates/organization_assemble_authentication/src/lib.rs",
            "shared::identity::caller_id_is",
        ),
        (
            "crates/message_assemble_communicate/src/lib.rs",
            "shared::identity::caller_id_is",
        ),
        ("crates/jpush/src/lib.rs", "shared::identity::caller_id_is"),
        (
            "crates/personal_extend/src/avatar.rs",
            "shared::identity::resolve_expr",
        ),
    ];
    let sources = sources();
    let mut missing = Vec::new();
    for (rel, helper) in SITES {
        let found = sources
            .iter()
            .find(|(path, _)| path.to_string_lossy().replace('\\', "/").ends_with(rel))
            .map(|(_, src)| calls_identity_helper(src, helper))
            .unwrap_or(false);
        if !found {
            missing.push(format!("{rel} 未在代码中调用 {helper}()"));
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}
