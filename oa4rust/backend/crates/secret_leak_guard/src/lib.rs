// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 仓库秘密泄露守卫的扫描原语（t278）。
//!
//! 守卫本体在 `tests/secrets_leak.rs`；这里只放可单测的纯函数与常量，方便自检
//! （破坏实验）与复用。设计取舍、白名单理由见守卫文件头。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// 超过该大小的文件不扫：秘密不会住在 MB 级数据文件里，读它只会拖慢守卫。
pub const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;

/// 二进制判定的采样窗口。
const TEXT_PROBE_BYTES: usize = 8000;

/// PEM 规则白名单（理由见守卫文件头）。
pub const PEM_ALLOWED: &[&str] = &["oa4rust/backend/crates/signature/src/lib.rs"];

/// JWT 规则白名单（理由见守卫文件头）。
pub const JWT_ALLOWED: &[&str] = &["oa4rust/backend/crates/auth/src/oidc.rs"];

/// 真值候选文件（相对仓库根）。缺失的文件会打印原因；全部缺失时显式 Skip。
pub const REAL_VALUE_FILES: &[&str] = &[
    "laiyipao/deploy/.local.keys",
    "oa4rust/backend/.local.keys",
    ".local.keys",
    "remote-config.env",
];

/// 从 CARGO_MANIFEST_DIR 向上找含 `.git` 的目录（worktree 的 `.git` 是文件，同样命中）。
pub fn repo_root() -> Option<PathBuf> {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        if dir.join(".git").exists() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// `git ls-files -z --cached --others --exclude-standard`：已跟踪 + 未忽略的未跟踪文件。
pub fn tracked_files(root: &Path) -> Vec<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .output()
        .expect("git ls-files 无法执行");
    assert!(
        out.status.success(),
        "git ls-files 失败（守卫没有执行，不是通过了）：{out:?}"
    );
    String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// 文本文件判定：前 8000 字节里没有 NUL。
pub fn is_text(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(TEXT_PROBE_BYTES)];
    !head.contains(&0)
}

/// 占位符/模板值不当作真值（真值文件里也可能有模板行）。
pub fn is_placeholder(v: &str) -> bool {
    const MARKERS: &[&str] = &[
        "<",
        "${",
        "{{",
        "}}",
        "localhost",
        "127.0.0.1",
        "0.0.0.0",
        "example",
        "changeme",
        "your-",
        "your_",
        "dummy",
        "replace",
        "xxxx",
    ];
    let lower = v.to_ascii_lowercase();
    MARKERS.iter().any(|m| lower.contains(m))
}

/// 解析 `KEY=VALUE`（支持 `export ` 前缀与成对引号），过滤占位符与过短值。
pub fn parse_values(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((_key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim().trim_matches(['"', '\'']);
        if value.len() < 8 || is_placeholder(value) {
            continue;
        }
        out.push(value.to_string());
    }
    out
}

/// 收集真值：返回 (来源文件, 值)。每个缺失/命中的文件都打印，绝不打印值本身。
pub fn real_values(root: &Path) -> Vec<(String, String)> {
    let mut values = Vec::new();
    for rel in REAL_VALUE_FILES {
        let path = root.join(rel);
        match fs::read(&path) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                let parsed = parse_values(&text);
                println!("真值来源 {rel}：解析出 {} 个值", parsed.len());
                for v in parsed {
                    values.push((rel.to_string(), v));
                }
            }
            Err(e) => {
                println!("真值来源 {rel}：跳过（{e}）");
            }
        }
    }
    values
}

/// PEM 私钥字面量：头部之后至少两行 base64 正文才算（纯头常量不算）。
pub fn pem_private_key_hits(text: &str) -> usize {
    let mut hits = 0;
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let t = line.trim();
        if t.starts_with("-----BEGIN ") && t.ends_with("PRIVATE KEY-----") {
            let mut body = 0;
            for next in lines.by_ref() {
                let n = next.trim();
                if n.starts_with("-----END ") {
                    break;
                }
                let is_b64 = n.len() >= 16
                    && n.chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='));
                if is_b64 {
                    body += 1;
                }
                if body >= 2 {
                    break;
                }
            }
            if body >= 2 {
                hits += 1;
            }
        }
    }
    hits
}

/// `root@<IP>`：root@ 之后紧跟数字点分地址。
pub fn root_at_ip_hits(text: &str) -> usize {
    let mut hits = 0;
    for (idx, _) in text.match_indices("root@") {
        let rest = &text[idx + 5..];
        let candidate: String = rest
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        if candidate.starts_with(|c: char| c.is_ascii_digit())
            && candidate.matches('.').count() >= 1
        {
            hits += 1;
        }
    }
    hits
}

/// JWT 字面量：三段、首段以 eyJ 开头（base64 的 `{"`）。
pub fn jwt_hits(text: &str) -> usize {
    let is_token = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    let mut hits = 0;
    for raw in text.split(|c: char| !is_token(c)) {
        let parts: Vec<&str> = raw.split('.').collect();
        if parts.len() == 3
            && parts[0].starts_with("eyJ")
            && parts[0].len() >= 11
            && parts[1].len() >= 8
            && parts[2].len() >= 8
        {
            hits += 1;
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 破坏实验：判据必须在注入样本上变红、在合法形态上放行。
    ///
    /// 样本在运行时拼出来，而不是写成字面量：守卫自己的源码也在扫描范围内，
    /// 一个字面量的完整样本会让守卫抓自己（自指误报）。
    #[test]
    fn catches_injected_samples() {
        // PEM：头部 + 两行 base64 正文命中；只有头常量不命中。
        let pem_sample = [
            "-----BEGIN PRIVATE KEY-----",
            "MIIEowIBAAKCAQEA",
            "MIIEowIBAAKCAQEB",
            "-----END PRIVATE KEY-----",
        ]
        .join("\n");
        assert_eq!(pem_private_key_hits(&pem_sample), 1);
        assert_eq!(pem_private_key_hits("-----BEGIN PRIVATE KEY-----"), 0);
        // JWT：三段命中；一段不命中。
        let jwt_sample = ["eyJhbGciOiJub25lIn0", "eyJzdWIiOiIxIn0", "c2lnbmF0dXJl"].join(".");
        assert_eq!(jwt_hits(&jwt_sample), 1);
        assert_eq!(jwt_hits("eyJhbGciOiJub25lIn0"), 0);
        // root@IP：点分地址命中；主机名不命中。
        let root_sample = format!("ssh root@{}", "203.0.113.9");
        assert_eq!(root_at_ip_hits(&root_sample), 1);
        assert_eq!(root_at_ip_hits("root@localhost"), 0);
        // 真值过滤：占位符与回环模板不参与比对，普通高熵串参与。
        assert!(is_placeholder("<TEST_HOST>"));
        assert!(is_placeholder("postgres://u:p@localhost:5432/db"));
        assert!(!is_placeholder("s3cr3t-value-xyz"));
        // KEY=VALUE 解析：export 前缀、引号、短值与占位符。
        let parsed = parse_values(
            "# c\nexport A=\"long-value-123\"\nB=short\nC=<YOUR_API_KEY>\nD=postgres://u:p@localhost:5432/db\n",
        );
        assert_eq!(parsed, vec!["long-value-123".to_string()]);
    }
}
