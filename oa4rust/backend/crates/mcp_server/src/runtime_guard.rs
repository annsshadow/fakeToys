// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! C2 — runtime guardrails (非回环强制鉴权 + 禁 mock 回退).
//!
//! Pure predicates extracted from the two binaries so they are unit-testable
//! under `cargo test --lib` without needing a real pool or binding a socket.

/// True for the three conventional loopback spellings; anything else is
/// treated as externally reachable and therefore requires an API key.
pub fn is_loopback_bind(addr: &str) -> bool {
    let host = addr
        .rsplit_once(':')
        .map(|(h, _)| h)
        .unwrap_or(addr)
        .trim_matches(['[', ']']);
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

/// Outcome of the non-loopback bind check.  `Err` is the hard-failure message
/// a binary must surface (warn→fail, exit non-zero).
pub fn validate_bind_security(bind_addr: &str, key: Option<&str>) -> Result<(), String> {
    if is_loopback_bind(bind_addr) {
        return Ok(());
    }
    if key.is_some_and(|k| !k.trim().is_empty()) {
        return Ok(());
    }
    Err(format!(
        "REFUSED to bind {bind_addr}: non-loopback MCP server requires MCP_API_KEY; \
         set a key or bind to 127.0.0.1/localhost/[::1]"
    ))
}

/// Mock database fallback is disabled unless the operator explicitly opts in.
/// Returns the validated DATABASE_URL, or a hard-failure message.
pub fn require_database_url(url: Option<&str>) -> Result<&str, String> {
    match url {
        Some(u) if !u.trim().is_empty() => Ok(u),
        _ => Err(
            "REFUSED to use an in-memory mock database: DATABASE_URL is required \
             (mock fallback disabled; set OA4RUST_ALLOW_MOCK_DB=1 only for local tests)"
                .to_string(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_spellings_are_recognized() {
        assert!(is_loopback_bind("127.0.0.1:3000"));
        assert!(is_loopback_bind("localhost:3000"));
        assert!(is_loopback_bind("[::1]:3000"));
        // Mutation: treating 0.0.0.0 as loopback defeats the hard-failure gate.
        assert!(!is_loopback_bind("0.0.0.0:3000"));
    }

    /// t178：独立 MCP server 读取的是 MCP_API_KEY（main.rs 常量），文案不得再写
    /// 主应用的 OA4RUST_API_KEY，否则运维会去配错变量。
    #[test]
    fn runtime_guard_message_names_mcp_api_key() {
        let err = validate_bind_security("0.0.0.0:3000", None).unwrap_err();
        assert!(err.contains("MCP_API_KEY"), "{err}");
        assert!(!err.contains("OA4RUST_API_KEY"), "{err}");
        assert!(err.contains("REFUSED"), "{err}");
    }

    #[test]
    fn non_loopback_with_key_passes_and_loopback_without_key_passes() {
        assert!(validate_bind_security("0.0.0.0:3000", Some("a-key")).is_ok());
        assert!(validate_bind_security("127.0.0.1:3000", None).is_ok());
    }

    #[test]
    fn empty_or_whitespace_key_does_not_bypass_gate() {
        assert!(validate_bind_security("0.0.0.0:3000", Some("")).is_err());
        assert!(validate_bind_security("0.0.0.0:3000", Some("   ")).is_err());
    }

    #[test]
    fn mock_fallback_is_disabled_without_database_url() {
        let err = require_database_url(None).unwrap_err();
        assert!(err.contains("DATABASE_URL"), "{err}");
        assert!(err.contains("REFUSED"), "{err}");
    }

    #[test]
    fn explicit_database_url_is_accepted() {
        // Shape only, no real host/credential — loopback placeholder.
        assert_eq!(
            require_database_url(Some("postgres://user:pass@localhost:5432/db")).unwrap(),
            "postgres://user:pass@localhost:5432/db"
        );
        assert!(require_database_url(Some("   ")).is_err());
    }
}
