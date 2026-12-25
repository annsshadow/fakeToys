// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! r656d：MCP tools/call 必须把调用者 Session 传入内部路由（t180 A2 / t188 ⑦ / t249）。
//!
//! 主应用 HTTP 子应用是唯一带身份的 MCP 入口：`src/main.rs` 必须以
//! `call_tool_with_session(..., Some(session))` 派发；`tool_bridge.rs` 只有在
//! `if let Some(session) = session` 分支里才能附 `Extension<Session>`，stdio/API-key
//! 的 `call_tool` 必须显式传 `None`。
//!
//! 这里用 syn 解析 AST 而不是按行匹配字符串（t247 的绕过反证）：
//! - 注释与字符串里的 anchor/decoy 不参与匹配；
//! - 派发点第二参数必须恒为 `Some(session)`（`None // Some(session)` 会红）；
//! - `call_tool_with_session` 内禁止重绑定 session 或对其调用方法（`session.and(None)` 会红）；
//! - `req_builder.extension(session)` 必须唯一、参数就是 session、且只在 `Some(session)` 分支内
//!   （删掉真调用只留注释 decoy 会红）。
//!
//! 运行期行为由 mcp_server 的 `mcp_tools_call_attaches_caller_session` 与 main.rs 的
//! `mcp_tools_call_requires_admin_before_dispatch` 证明；这里锁定源码形状。

use std::path::Path;

use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, ExprIf, ExprMethodCall, File, Local, Pat};

fn read(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn parse(rel: &str, src: &str) -> File {
    syn::parse_file(src).unwrap_or_else(|e| panic!("parse {rel}: {e}"))
}

fn path_ends_with(path: &syn::Path, name: &str) -> bool {
    path.segments.last().is_some_and(|seg| seg.ident == name)
}

fn is_path(expr: &Expr, name: &str) -> bool {
    matches!(expr, Expr::Path(p) if p.qself.is_none() && path_ends_with(&p.path, name))
}

fn pat_binds(pat: &Pat, name: &str) -> bool {
    match pat {
        Pat::Ident(p) => p.ident == name,
        Pat::TupleStruct(p) => p.elems.iter().any(|e| pat_binds(e, name)),
        Pat::Tuple(p) => p.elems.iter().any(|e| pat_binds(e, name)),
        Pat::Struct(p) => p.fields.iter().any(|f| pat_binds(&f.pat, name)),
        Pat::Or(p) => p.cases.iter().any(|c| pat_binds(c, name)),
        Pat::Reference(p) => pat_binds(&p.pat, name),
        Pat::Paren(p) => pat_binds(&p.pat, name),
        Pat::Slice(p) => p.elems.iter().any(|e| pat_binds(e, name)),
        Pat::Type(p) => pat_binds(&p.pat, name),
        _ => false,
    }
}

// ───────────────────────── main.rs：派发点第二参数 ─────────────────────────

#[derive(Default)]
struct DispatchScan {
    calls: Vec<Vec<Expr>>,
}

impl<'ast> Visit<'ast> for DispatchScan {
    fn visit_expr_call(&mut self, node: &'ast ExprCall) {
        if is_path(&node.func, "call_tool_with_session") {
            self.calls.push(node.args.iter().cloned().collect());
        }
        visit::visit_expr_call(self, node);
    }

    fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
        if node.method == "call_tool_with_session" {
            self.calls.push(node.args.iter().cloned().collect());
        }
        visit::visit_expr_method_call(self, node);
    }
}

fn check_main_dispatch(file: &File) -> Result<(), String> {
    let mut scan = DispatchScan::default();
    scan.visit_file(file);
    if scan.calls.len() != 1 {
        return Err(format!(
            "tools/call 只允许一个 call_tool_with_session 派发点，实际 {}",
            scan.calls.len()
        ));
    }
    let args = &scan.calls[0];
    if args.len() != 2 {
        return Err(format!("派发点必须恰好两个参数，实际 {}", args.len()));
    }
    let carries_session = match &args[1] {
        Expr::Call(call) => {
            is_path(&call.func, "Some") && call.args.len() == 1 && is_path(&call.args[0], "session")
        }
        _ => false,
    };
    if !carries_session {
        return Err("派发点第二参数必须是 Some(session)".to_string());
    }
    Ok(())
}

// ───────────────────── tool_bridge.rs：session 使用形状 ─────────────────────

#[derive(Default)]
struct BridgeScan {
    in_some_branch: usize,
    extension_calls: usize,
    extension_outside_some: usize,
    extension_wrong_arg: usize,
    session_rebinds: Vec<&'static str>,
    session_methods: Vec<String>,
    dispatch_none: usize,
    dispatch_other: usize,
}

impl BridgeScan {
    fn record_dispatch(&mut self, args: &syn::punctuated::Punctuated<Expr, syn::Token![,]>) {
        if args.len() == 2 && is_path(&args[1], "None") {
            self.dispatch_none += 1;
        } else {
            self.dispatch_other += 1;
        }
    }
}

impl<'ast> Visit<'ast> for BridgeScan {
    fn visit_expr_if(&mut self, node: &'ast ExprIf) {
        let is_session_some = match &*node.cond {
            Expr::Let(let_expr) => {
                pat_binds(&let_expr.pat, "session") && is_path(&let_expr.expr, "session")
            }
            _ => false,
        };
        self.visit_expr(&node.cond);
        if is_session_some {
            self.in_some_branch += 1;
            self.visit_block(&node.then_branch);
            self.in_some_branch -= 1;
        } else {
            self.visit_block(&node.then_branch);
        }
        if let Some((_, else_expr)) = &node.else_branch {
            self.visit_expr(else_expr);
        }
    }

    fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
        let method = node.method.to_string();
        if is_path(&node.receiver, "req_builder") && method == "extension" {
            self.extension_calls += 1;
            if self.in_some_branch == 0 {
                self.extension_outside_some += 1;
            }
            if !(node.args.len() == 1 && is_path(&node.args[0], "session")) {
                self.extension_wrong_arg += 1;
            }
        }
        if is_path(&node.receiver, "session") {
            self.session_methods.push(method);
        }
        if node.method == "call_tool_with_session" {
            self.record_dispatch(&node.args);
        }
        visit::visit_expr_method_call(self, node);
    }

    fn visit_local(&mut self, node: &'ast Local) {
        if pat_binds(&node.pat, "session") {
            self.session_rebinds.push("let");
        }
        visit::visit_local(self, node);
    }

    fn visit_expr_assign(&mut self, node: &'ast syn::ExprAssign) {
        if is_path(&node.left, "session") {
            self.session_rebinds.push("assign");
        }
        visit::visit_expr_assign(self, node);
    }

    fn visit_expr_call(&mut self, node: &'ast ExprCall) {
        if is_path(&node.func, "call_tool_with_session") {
            self.record_dispatch(&node.args);
        }
        visit::visit_expr_call(self, node);
    }
}

struct FnScan<'a> {
    target: &'a str,
    scans: Vec<BridgeScan>,
}

impl<'a> FnScan<'a> {
    fn scan(&mut self, block: &syn::Block) {
        let mut scan = BridgeScan::default();
        scan.visit_block(block);
        self.scans.push(scan);
    }
}

impl<'ast, 'a> Visit<'ast> for FnScan<'a> {
    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        if node.sig.ident == self.target {
            self.scan(&node.block);
        }
        visit::visit_item_fn(self, node);
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        if node.sig.ident == self.target {
            self.scan(&node.block);
        }
        visit::visit_impl_item_fn(self, node);
    }
}

fn scan_fn(file: &File, target: &str) -> BridgeScan {
    let mut finder = FnScan {
        target,
        scans: Vec::new(),
    };
    finder.visit_file(file);
    assert_eq!(
        finder.scans.len(),
        1,
        "fn {target} 必须恰好一个，实际 {}",
        finder.scans.len()
    );
    finder.scans.pop().expect("已断言恰好一个")
}

fn check_bridge(file: &File) -> Result<(), String> {
    let dispatch = scan_fn(file, "call_tool_with_session");
    if dispatch.extension_calls != 1 {
        return Err(format!(
            "req_builder.extension 必须恰好一次，实际 {}",
            dispatch.extension_calls
        ));
    }
    if dispatch.extension_outside_some != 0 {
        return Err("Request extension 只允许在 if let Some(session) 分支内附加".to_string());
    }
    if dispatch.extension_wrong_arg != 0 {
        return Err("Request extension 的参数必须是 session".to_string());
    }
    if !dispatch.session_rebinds.is_empty() {
        return Err(format!(
            "禁止重绑定 session（如 session.and(None)）: {:?}",
            dispatch.session_rebinds
        ));
    }
    if !dispatch.session_methods.is_empty() {
        return Err(format!(
            "禁止对 session 调用方法（如 and/map/take）: {:?}",
            dispatch.session_methods
        ));
    }

    let stdio = scan_fn(file, "call_tool");
    if stdio.dispatch_none != 1 || stdio.dispatch_other != 0 {
        return Err(format!(
            "stdio/API-key 的 call_tool 必须恰好一次 call_tool_with_session(..., None)，实际 None={} other={}",
            stdio.dispatch_none, stdio.dispatch_other
        ));
    }
    Ok(())
}

fn main_file() -> File {
    parse("src/main.rs", &read("src/main.rs"))
}

fn bridge_file() -> File {
    parse(
        "crates/mcp_server/src/tool_bridge.rs",
        &read("crates/mcp_server/src/tool_bridge.rs"),
    )
}

#[test]
fn every_tool_dispatch_attaches_caller_session() {
    check_main_dispatch(&main_file()).unwrap_or_else(|e| panic!("main.rs: {e}"));
    check_bridge(&bridge_file()).unwrap_or_else(|e| panic!("tool_bridge.rs: {e}"));
}

#[test]
fn comment_anchors_and_decoys_do_not_satisfy_the_guard() {
    let main_src = read("src/main.rs");
    // 正常代码 + 注释 decoy：仍然通过。
    let with_decoy =
        format!("{main_src}\n// bridge.call_tool_with_session(tool_call, Some(session))\n");
    let file = parse("src/main.rs(decoy)", &with_decoy);
    check_main_dispatch(&file).expect("注释里的 anchor 不应影响正常代码判定");
    // 真派发被换成无参调用、旧 anchor 只留在注释里：必须红。
    let removed = main_src.replace(
        "call_tool_with_session(tool_call, Some(session))",
        "call_tool(/* call_tool_with_session(tool_call, Some(session)) */)",
    );
    assert_ne!(removed, main_src, "变异锚点必须存在");
    let file = parse("src/main.rs(commented)", &removed);
    assert!(
        check_main_dispatch(&file).is_err(),
        "删除真派发只留注释必须红"
    );
}

#[test]
fn mutant_main_none_with_some_anchor_is_red() {
    // M1c：Some(session) → None，同时保留 Some(session) 注释 anchor。
    let main_src = read("src/main.rs");
    let mutant = main_src.replace(
        "call_tool_with_session(tool_call, Some(session))",
        "call_tool_with_session(tool_call, None /* Some(session) */)",
    );
    assert_ne!(mutant, main_src, "变异锚点必须存在");
    let file = parse("src/main.rs(M1c)", &mutant);
    let err = check_main_dispatch(&file).expect_err("M1c 必须红");
    assert!(err.contains("Some(session)"), "错误应指明第二参数: {err}");
}

#[test]
fn mutant_main_none_without_anchor_is_red() {
    // M2c 对照：无 anchor 的 None。
    let main_src = read("src/main.rs");
    let mutant = main_src.replace(
        "call_tool_with_session(tool_call, Some(session))",
        "call_tool_with_session(tool_call, None)",
    );
    assert_ne!(mutant, main_src, "变异锚点必须存在");
    let file = parse("src/main.rs(M2c)", &mutant);
    assert!(check_main_dispatch(&file).is_err(), "M2c 必须红");
}

#[test]
fn mutant_bridge_session_rebinding_is_red() {
    // M3：在派发前静默丢弃身份。
    let bridge_src = read("crates/mcp_server/src/tool_bridge.rs");
    let mutant = bridge_src.replace(
        "        let name = &params.name;",
        "        let session = session.and(None::<Session>);\n        let name = &params.name;",
    );
    assert_ne!(mutant, bridge_src, "变异锚点必须存在");
    let file = parse("tool_bridge.rs(M3)", &mutant);
    let err = check_bridge(&file).expect_err("M3 必须红");
    assert!(
        err.contains("重绑定") || err.contains("调用方法"),
        "错误应指明重绑定: {err}"
    );
}

#[test]
fn mutant_bridge_comment_decoy_without_extension_is_red() {
    // M4：删除真的 extension，只留注释 decoy。
    let bridge_src = read("crates/mcp_server/src/tool_bridge.rs");
    let mutant = bridge_src.replace(
        "            req_builder.extension(session)",
        "            // req_builder.extension(session)",
    );
    assert_ne!(mutant, bridge_src, "变异锚点必须存在");
    let file = parse("tool_bridge.rs(M4)", &mutant);
    assert!(check_bridge(&file).is_err(), "M4 注释 decoy 必须红");
}
