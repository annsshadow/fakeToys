// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! r656c：身份解析不得跨列 OR 混用（t188 ⑤ / t180 E1）。
//!
//! `auth_person.id` 与 `auth_person.unique_id` 是两列独立唯一键，值可碰撞；
//! 任何 `unique_id = $N OR id = $N`（含反序、含夹 name）的写法都会把碰撞者当成
//! 被撞者。统一口径：`shared_db::identity`（unique_id 优先、歧义 fail-closed）。
//!
//! 只扫代码行：以 `//` 开头的散文注释与文档注释不计。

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
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("crates");
    let mut files = Vec::new();
    rust_files(&root, &mut files);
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

fn is_comment(line: &str) -> bool {
    line.trim_start().starts_with("//")
}

/// 提取 `[p.|ap.|m.]<column> = <占位符>` 的占位符（`$N` 或 `{...}`）。
/// 列名必须是完整标识符：`unique_id` 里的 `id`、`person_id` 等不算 `id` 列。
fn column_placeholders(line: &str, column: &str) -> Vec<String> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(rel) = line[from..].find(column) {
        let pos = from + rel;
        from = pos + column.len();
        let prev_ok =
            pos == 0 || !(bytes[pos - 1].is_ascii_alphanumeric() || bytes[pos - 1] == b'_');
        if !prev_ok {
            continue;
        }
        let rest = &line[from..];
        let Some(eq) = rest.find('=') else { continue };
        // `=` 之前只能是空白（或列名后紧跟空白），避免 `id <> $1` 之类。
        if !rest[..eq].trim().is_empty() {
            continue;
        }
        let after = rest[eq + 1..].trim_start();
        let token = if let Some(stripped) = after.strip_prefix('$') {
            let digits: String = stripped
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if digits.is_empty() {
                continue;
            }
            format!("${digits}")
        } else if after.starts_with('{') {
            if let Some(end) = after.find('}') {
                after[..=end].to_string()
            } else {
                continue;
            }
        } else {
            continue;
        };
        out.push(token);
    }
    out
}

/// 同一行里 `unique_id` 与 `id` 使用同一占位符（跨列 OR 的核心风险）。
fn cross_column_or(line: &str) -> bool {
    if !line.contains("OR") {
        return false;
    }
    let unique = column_placeholders(line, "unique_id");
    let ids = column_placeholders(line, "id");
    unique.iter().any(|token| ids.contains(token))
}

#[test]
fn identity_resolution_has_no_cross_column_or() {
    let mut hits = Vec::new();
    for (path, src) in sources() {
        for (idx, line) in src.lines().enumerate() {
            if is_comment(line) {
                continue;
            }
            if cross_column_or(line) {
                hits.push(format!("{}:{}: {}", path.display(), idx + 1, line.trim()));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "cross-column OR between unique_id and id must go through shared_db::identity; found {}:\n{}",
        hits.len(),
        hits.join("\n")
    );
}

/// t185 ① / t188 ④：AdminCache 以原始会话串为 key 且无 TTL/失效路径；删除后全仓 0 命中。
#[test]
fn admin_cache_is_not_keyed_by_raw_session_string() {
    let hits: Vec<String> = sources()
        .into_iter()
        .filter(|(_, src)| src.contains("AdminCache"))
        .map(|(path, _)| path.display().to_string())
        .collect();
    assert!(
        hits.is_empty(),
        "AdminCache must be removed (or keyed by resolved person_id with TTL); found in: {hits:?}"
    );
}

/// t244：t178 遗留的 6 处副本必须走 shared_db::identity，不得回退到跨列 OR。
///
/// 碰撞行为由 shared_db::identity 的解析与真库用例统一证明（unique 优先、
/// 跨列碰撞拒绝）；这里锁定每个站点仍引用统一解析。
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
    for (rel, anchor) in SITES {
        let found = sources
            .iter()
            .find(|(path, _)| path.to_string_lossy().replace('\\', "/").ends_with(rel))
            .map(|(_, src)| src.contains(anchor))
            .unwrap_or(false);
        if !found {
            missing.push(format!("{rel} 未引用 {anchor}"));
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}
