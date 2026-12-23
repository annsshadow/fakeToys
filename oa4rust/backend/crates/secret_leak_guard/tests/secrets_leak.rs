// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 秘密与环境数据泄露守卫（t278；参照 laiyipao/server/internal/domain/secrets_leak_test.go）
//!
//! 扫描 `git ls-files --cached --others --exclude-standard` 的全集（已跟踪 + 未忽略的未跟踪
//! 文件），只对文本文件做四类检查：
//!   1. **真值子串**：从 `.local.keys` / `remote-config.env` 读取真实值，命中即失败；
//!      一个真值文件都找不到时**显式 Skip 并打印原因**（不是「通过了」）。
//!   2. **私钥 PEM 字面量**：`-----BEGIN ... PRIVATE KEY-----` 之后必须有 base64 正文，
//!      只有头常量不算。
//!   3. **`root@<IP>` 登录**：按 IP 直接 root 登录的定位信息。
//!   4. **JWT 字面量**：`header.payload.signature` 三段。
//!
//! 白名单（每条都注明理由，新增白名单必须同样给出理由）：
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
    JWT_ALLOWED, MAX_FILE_BYTES, PEM_ALLOWED, REAL_VALUE_FILES, is_text, jwt_hits,
    pem_private_key_hits, real_values, repo_root, root_at_ip_hits, tracked_files,
};
use std::fs;

#[test]
fn no_secret_leaks() {
    let Some(root) = repo_root() else {
        println!("SKIP：从 CARGO_MANIFEST_DIR 向上找不到 .git 目录，守卫没有执行（不是通过了）");
        return;
    };
    let files = tracked_files(&root);
    println!(
        "扫描 {} 个文件（仓库根 {root})",
        files.len(),
        root = root.display()
    );
    let values = real_values(&root);
    if values.is_empty() {
        println!(
            "SKIP 真值子串检查：{} 都不存在，这条守卫没有执行（不是通过了）",
            REAL_VALUE_FILES.join(" / ")
        );
    } else {
        println!("真值子串检查：{} 个值参与比对", values.len());
    }

    let mut violations: Vec<String> = Vec::new();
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
        let text = String::from_utf8_lossy(&bytes);

        // 1. 真值子串（只报来源，不报值）。
        for (source, value) in &values {
            if text.contains(value.as_str()) {
                violations.push(format!("{rel}: 含来自 {source} 的真值（已隐藏）"));
            }
        }
        // 2. 私钥 PEM 字面量。
        if !PEM_ALLOWED.contains(&rel.as_str()) && pem_private_key_hits(&text) > 0 {
            violations.push(format!("{rel}: 私钥 PEM 字面量"));
        }
        // 3. root@IP 登录。
        if root_at_ip_hits(&text) > 0 {
            violations.push(format!("{rel}: root@<IP> 登录"));
        }
        // 4. JWT 字面量。
        if !JWT_ALLOWED.contains(&rel.as_str()) && jwt_hits(&text) > 0 {
            violations.push(format!("{rel}: JWT 字面量"));
        }
    }

    assert!(
        violations.is_empty(),
        "发现 {} 处秘密/环境数据泄露（占位符与白名单见测试文件头）：\n{}",
        violations.len(),
        violations.join("\n")
    );
}
