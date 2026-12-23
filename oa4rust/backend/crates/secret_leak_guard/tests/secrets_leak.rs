// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 秘密与环境数据泄露守卫（t278；SKIP 语义与行号输出按 t290 统一约定，t294）
//!
//! 参照 laiyipao/server/internal/domain/secrets_leak_test.go。扫描
//! `git ls-files --cached --others --exclude-standard` 的全集（已跟踪 + 未忽略的未跟踪
//! 文件），只对文本文件做四类检查：
//!   1. **真值子串**：从 `.local.keys` / `remote-config.env` 读取真实值，命中即失败。
//!      需要真值文件，所以是 `#[ignore]` 的独立测试 `real_value_substring_no_leaks`：
//!      默认运行显示 `ignored`（显式 SKIP，不是通过），CI 日志同样可见；有真值文件时用
//!      `cargo test -p secret_leak_guard -- --include-ignored --nocapture` 执行；
//!      被显式执行却没有真值文件时直接失败（SKIP ≠ 通过）。
//!   2. **私钥 PEM 字面量**：`-----BEGIN ... PRIVATE KEY-----` 之后必须有 base64 正文，
//!      只有头常量不算。
//!   3. **`root@<IP>` 登录**：按 IP 直接 root 登录的定位信息。
//!   4. **JWT 字面量**：`header.payload.signature` 三段。
//!
//! 命中一律只输出 `相对路径:行: 规则名`，绝不打印值或片段。
//!
//! 白名单（文件级，每条都注明理由与行号，新增白名单必须同样给出理由）：
//!   - `oa4rust/backend/crates/signature/src/lib.rs`（仅 PEM 规则）：该文件有 PEM 头常量
//!     与 `TEST_PRIVATE_KEY`（:823）自签测试夹具，被签名单测使用（:875/:908/:1034）；
//!     没有真实私钥。
//!   - `oa4rust/backend/crates/auth/src/oidc.rs`（仅 JWT 规则）：命中只来自
//!     `#[cfg(test)]` 模块里的 VALID_TOKEN / EXPIRED_TOKEN 夹具（:291-292）。
//!
//! 刻意**不做**通用「禁止公网 IP / 真实域名」规则：仓库里有大量版本号形态与 CGNAT 段的
//! 地址，这类规则会立刻变成噪声，而噪声守卫最终会被白名单绕过（教训见 laiyipao 守卫
//! :43-45 与 docs/shared/solutions/security-issues/secret-and-environment-info-governance.md:43）。
//! 真实域名 / IP 的定位信息由第 1 条（真值子串）与根级 gitleaks 兜底。

use secret_leak_guard::{
    JWT_ALLOWED, MAX_FILE_BYTES, PEM_ALLOWED, is_text, jwt_hit_lines, line_of,
    pem_private_key_hit_lines, real_values, repo_root, root_at_ip_hit_lines, tracked_files,
    truth_value_skip_reason,
};
use std::fs;
use std::path::Path;

/// 扫描 git ls-files 全集里的文本文件，回调 (相对路径, 文本)。
fn for_each_text_file(root: &Path, mut visit: impl FnMut(&str, &str)) {
    let files = tracked_files(root);
    println!("扫描 {} 个文件（仓库根 {}）", files.len(), root.display());
    for rel in &files {
        let path = root.join(rel);
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        if !is_text(&bytes) {
            continue;
        }
        visit(rel, &String::from_utf8_lossy(&bytes));
    }
}

/// 找不到仓库根时守卫无法执行：按设计判失败，绝不打印后变绿。
fn require_repo_root() -> std::path::PathBuf {
    repo_root().expect("从 CARGO_MANIFEST_DIR 向上找不到 .git：守卫没有执行，这不是通过")
}

/// 结构规则（不需要真值文件）：PEM 私钥字面量 / root@IP 登录 / JWT 字面量。
/// 一处命中即失败；输出只有 `文件:行: 规则名`。
#[test]
fn no_secret_leaks() {
    let root = require_repo_root();
    let mut violations: Vec<String> = Vec::new();
    for_each_text_file(&root, |rel, text| {
        if !PEM_ALLOWED.contains(&rel) {
            for line in pem_private_key_hit_lines(text) {
                violations.push(format!("{rel}:{line}: pem-private-key"));
            }
        }
        for line in root_at_ip_hit_lines(text) {
            violations.push(format!("{rel}:{line}: root-at-ip"));
        }
        if !JWT_ALLOWED.contains(&rel) {
            for line in jwt_hit_lines(text) {
                violations.push(format!("{rel}:{line}: jwt-literal"));
            }
        }
    });
    assert!(
        violations.is_empty(),
        "发现 {} 处秘密/环境数据泄露（格式 文件:行: 规则名；白名单与理由见测试文件头）：\n{}",
        violations.len(),
        violations.join("\n")
    );
}

/// 真值子串检查：需要本机真值文件（见 `REAL_VALUE_FILES`）。
///
/// 默认 `#[ignore]`：`cargo test` 输出里是 `ignored`（显式 SKIP，不是通过），
/// CI 日志同样可见；有真值文件时用 `-- --include-ignored` 执行。被显式执行却没有
/// 真值文件时直接失败并说明原因，绝不静默变绿。
#[test]
#[ignore = "需要真值文件（.local.keys / remote-config.env）：ignored 是 SKIP 不是通过；有真值时加 --include-ignored"]
fn real_value_substring_no_leaks() {
    let root = require_repo_root();
    let values = real_values(&root);
    if let Some(reason) = truth_value_skip_reason(&values) {
        panic!("SKIP 真值子串检查：{reason}（这条守卫没有执行，不是通过了）");
    }
    println!("真值子串检查：{} 个值参与比对", values.len());
    let mut violations: Vec<String> = Vec::new();
    for_each_text_file(&root, |rel, text| {
        for (_source, value) in &values {
            if let Some(line) = line_of(text, value) {
                violations.push(format!("{rel}:{line}: real-value-substring"));
            }
        }
    });
    assert!(
        violations.is_empty(),
        "发现 {} 处真值命中（格式 文件:行: 规则名；值来自真值文件且绝不打印）：\n{}",
        violations.len(),
        violations.join("\n")
    );
}
