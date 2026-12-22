// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! r656d：MCP tools/call 必须把调用者 Session 传入内部路由（t180 A2 / t188 ⑦）。
//!
//! 主应用 HTTP 子应用是唯一带身份的 MCP 入口：`src/main.rs` 必须以
//! `call_tool_with_session(..., Some(session))` 派发；`tool_bridge.rs` 只有在
//! `Some(session)` 分支里才能附 `Extension<Session>`，stdio/API-key 的
//! `call_tool` 必须显式传 `None`。运行期行为由 mcp_server 的
//! `mcp_tools_call_attaches_caller_session` 证明，这里锁定源码形状。

use std::path::Path;

fn read(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

#[test]
fn every_tool_dispatch_attaches_caller_session() {
    let main_src = read("src/main.rs");
    let bridge_src = read("crates/mcp_server/src/tool_bridge.rs");

    let dispatch_lines: Vec<usize> = main_src
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains("call_tool_with_session("))
        .map(|(idx, _)| idx + 1)
        .collect();
    assert_eq!(
        dispatch_lines.len(),
        1,
        "tools/call 只允许一个派发点，实际: {dispatch_lines:?}"
    );
    let dispatch_line = dispatch_lines[0];
    let window: String = main_src
        .lines()
        .skip(dispatch_line - 1)
        .take(3)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        window.contains("Some(session)"),
        "main.rs:{dispatch_line} 的 tools/call 必须携带 Some(session): {window}"
    );

    assert!(
        bridge_src.contains("self.call_tool_with_session(params, None).await"),
        "stdio/API-key 的 call_tool 必须显式传 None，不得默认带身份"
    );
    let attach_line = bridge_src
        .lines()
        .position(|line| line.contains("req_builder.extension(session)"))
        .map(|idx| idx + 1)
        .expect("call_tool_with_session 必须把 Session 附到内部请求");
    let guard_window: String = bridge_src
        .lines()
        .skip(attach_line.saturating_sub(3))
        .take(3)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        guard_window.contains("if let Some(session) = session"),
        "tool_bridge.rs:{attach_line} 的 extension 必须只在 Some 分支内: {guard_window}"
    );
}
