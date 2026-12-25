// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 仓库秘密泄露守卫的扫描原语（t278；SKIP 语义与行号输出按 t290 统一约定，t294）。
//!
//! 守卫本体在 `tests/secrets_leak.rs`；这里只放可单测的纯函数与常量，方便自检
//! （破坏实验）与复用。命中一律以行号返回（守卫输出 `文件:行: 规则名`，绝不打印
//! 值或片段）；真值文件缺失时由 [`truth_value_skip_reason`] 给出 SKIP 原因。
//! 设计取舍、白名单理由见守卫文件头。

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

/// 真值候选文件（相对仓库根）。缺失的文件会打印原因；全部缺失时由
/// [`truth_value_skip_reason`] 返回原因：这是显式 SKIP，不是通过。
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

/// 真值子串检查是否只能跳过：`Some(原因)` 表示没有可用的真值文件。
///
/// SKIP 不是通过：调用方必须让「未执行」保持可见（守卫里是 `#[ignore]` 的独立
/// 测试），绝不静默返回成功。
pub fn truth_value_skip_reason(values: &[(String, String)]) -> Option<String> {
    if values.is_empty() {
        Some(format!(
            "{} 都不存在或没有可解析的值",
            REAL_VALUE_FILES.join(" / ")
        ))
    } else {
        None
    }
}

/// 第一处包含 `needle` 的行号（1-based）；用于真值子串命中的定位输出。
pub fn line_of(text: &str, needle: &str) -> Option<usize> {
    text.lines().position(|l| l.contains(needle)).map(|i| i + 1)
}

/// PEM 私钥字面量命中行号（1-based，报 BEGIN 行）：头部之后至少两行 base64
/// 正文才算（纯头常量不算）。
pub fn pem_private_key_hit_lines(text: &str) -> Vec<usize> {
    let mut hits = Vec::new();
    let mut lines = text.lines().enumerate();
    while let Some((idx, line)) = lines.next() {
        let t = line.trim();
        if t.starts_with("-----BEGIN ") && t.ends_with("PRIVATE KEY-----") {
            let mut body = 0;
            for (_n, next) in lines.by_ref() {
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
                hits.push(idx + 1);
            }
        }
    }
    hits
}

/// PEM 私钥字面量个数。
pub fn pem_private_key_hits(text: &str) -> usize {
    pem_private_key_hit_lines(text).len()
}

/// `root@<IP>` 命中行号（1-based，每个命中一次）：root@ 之后紧跟数字点分地址。
pub fn root_at_ip_hit_lines(text: &str) -> Vec<usize> {
    let mut hits = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        for (at, _) in line.match_indices("root@") {
            let rest = &line[at + 5..];
            let candidate: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            if candidate.starts_with(|c: char| c.is_ascii_digit())
                && candidate.matches('.').count() >= 1
            {
                hits.push(idx + 1);
            }
        }
    }
    hits
}

/// `root@<IP>` 登录个数。
pub fn root_at_ip_hits(text: &str) -> usize {
    root_at_ip_hit_lines(text).len()
}

fn is_jwt_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')
}

/// JWT 字面量命中行号（1-based，每个命中一次）：三段、首段以 eyJ 开头
/// （base64 的 `{"`）。
pub fn jwt_hit_lines(text: &str) -> Vec<usize> {
    let mut hits = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        for raw in line.split(|c: char| !is_jwt_char(c)) {
            let parts: Vec<&str> = raw.split('.').collect();
            if parts.len() == 3
                && parts[0].starts_with("eyJ")
                && parts[0].len() >= 11
                && parts[1].len() >= 8
                && parts[2].len() >= 8
            {
                hits.push(idx + 1);
            }
        }
    }
    hits
}

/// JWT 字面量个数。
pub fn jwt_hits(text: &str) -> usize {
    jwt_hit_lines(text).len()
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

    /// 行号：命中必须报出准确的文件内行号，守卫输出统一为 `文件:行: 规则名`。
    #[test]
    fn hit_lines_report_exact_lines() {
        // 样本运行时拼接：守卫自己也扫描源码，字面样本会自指误报。
        let pem = [
            "x".to_string(),
            ["-----BEGIN ", "PRIVATE KEY-----"].concat(),
            "A".repeat(20),
            "B".repeat(20),
            ["-----END ", "PRIVATE KEY-----"].concat(),
        ]
        .join("\n");
        assert_eq!(pem_private_key_hit_lines(&pem), vec![2]);
        let root = format!("a\nb\nssh root@{}\n", "203.0.113.9");
        assert_eq!(root_at_ip_hit_lines(&root), vec![3]);
        let jwt = format!(
            "x\n{}",
            ["eyJhbGciOiJub25lIn0", "eyJzdWIiOiIxIn0", "c2lnbmF0dXJl"].join(".")
        );
        assert_eq!(jwt_hit_lines(&jwt), vec![2]);
        assert_eq!(line_of("a\nb\nhit\n", "hit"), Some(3));
        assert_eq!(line_of("a\nb\n", "hit"), None);
    }

    /// 真值文件缺失 = SKIP（不是通过）：必须给出原因，绝不静默返回。
    #[test]
    fn skip_reason_when_no_truth_files() {
        let values = vec![("f".to_string(), "long-value-123".to_string())];
        assert_eq!(truth_value_skip_reason(&values), None);
        let reason = truth_value_skip_reason(&[]).expect("缺失时必须给出 SKIP 原因");
        assert!(reason.contains("都不存在或没有可解析的值"), "{reason}");
        // 空目录里没有任何真值文件：real_values 返回空，由调用方判 SKIP。
        let dir = std::env::temp_dir().join(format!("secret-leak-guard-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("建临时目录");
        assert!(real_values(&dir).is_empty());
        fs::remove_dir_all(&dir).ok();
    }
}
