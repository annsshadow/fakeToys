#!/usr/bin/env python3
# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""
generate_parity_tests.py — Phase 4 U4.1 Parity Regression Suite generator.

Reads docs/audits/interface-alignment-report.json and scans each mapped Rust crate
for axum route registrations (`.route("...", get/post/...)`), then emits a Rust
test file at crates/parity/src/generated_tests.rs.

Strategy:
  - The parity crate depends on oa4rust (dev-dep).
  - The Python script discovers routes from each crate's source.
  - The generated tests build a *per-crate* sub-router via the crate's `router(pool)`
    function and assert each route is registered (not 404) using
    `tower::util::ServiceExt::oneshot`.

Output:
  crates/parity/src/generated_tests.rs
"""

import json
import os
import re
import sys
from pathlib import Path
from typing import Dict, List, Optional, Tuple

# 剥 Rust 注释（保留字符串/字符字面量）：九类安全重设计起，部分 `.route(`
# 与路径字面量之间插了 `//` 说明注释（如 9eec1d158 的 check/password POST），
# ROUTE_RE 直接扫原文会把这类路由漏掉 → 再生净删/漏加路由。与 gen_mcp_tools.py
# 共用同一实现（单一权威），故直接 import 不复制。
sys.path.insert(0, str(Path(__file__).resolve().parent))
# R219：与 gen_mcp_tools / gen_openapi_paths / generate_handler_tests 共用 O16 权威解析，
# 避免首参只认字面量、handler 前缀被截成伪 crate 两类寄生 bug。
from gen_mcp_tools import (
    strip_rust_comments,
    strip_cfg_test_blocks,
    resolve_route_path,
    parse_routes_from_file,
    _mask_strings,
)
from generate_handler_tests import _fallback_path_from_expr

# ── Paths ─────────────────────────────────────────────────────────────────────
# BASE is the workspace root (parent of oa4rust/), where docs/ lives.
# 2026-10-01 三端归一后本脚本位于 oa4rust/backend/scripts/，需四级 parent 才到
# repo 根；crates 同在 oa4rust/backend/ 下（旧布局 oa4rust/crates 已不存在）。
BASE = Path(__file__).resolve().parent.parent.parent.parent
REPORT_PATH = BASE / "docs" / "audits" / "interface-alignment-report.json"
# 仓库去历史化后 docs/audits/interface-alignment-report.json 已被移走（当前工作树
# 不存在）；回退到归档快照 docs/work/cross/audits/2026-08-12-001-interface-alignment-report.json
# （t273 把根目录 .tmp-interface-alignment-report.json 转正归档到此，根目录 .tmp-*
# 不再入库）。两处都不存在时 FATAL，不静默用空报告生成。
ARCHIVE_REPORT_PATH = (
    BASE / "docs" / "work" / "cross" / "audits" / "2026-08-12-001-interface-alignment-report.json"
)
CRATES_DIR = BASE / "oa4rust" / "backend" / "crates"
OUTPUT_PATH = CRATES_DIR / "parity" / "src" / "generated_tests.rs"
SPEC_PATH = Path(__file__).resolve().parent.parent / "crates" / "parity" / "src" / "behavior_specs.rs"

# ── Regexes ───────────────────────────────────────────────────────────────────
# R219：ROUTE_RE 退役。旧版第 3 组 (\w+) 遇 crate:: 截成伪 handler，首参强制双引号
# 字面量漏掉 &fmt/format! 动态路由；现统一走 gen_mcp_tools.parse_routes_from_file。
METHOD_HANDLER_RE = re.compile(
    r'\b(get|post|put|delete|patch|head|options)\s*\(\s*(?:\w+::)*(\w+)'
)
ROUTER_FN_RE = re.compile(r'pub\s+(async\s+)?fn\s+(\w*router\w*)\s*\(([^)]*)\)')

# C1 最小切片：从 parity/src/behavior_specs.rs 读取 45 条行为真相表。
# 键为 (method 大写, 请求路径)，路径归一规则与 generate_route_test_single 一致
# （`{param}` → `test-id`），使 spec 能命中生成物的 .uri() 值。
SPEC_ENTRY_RE = re.compile(
    r'BehaviorSpec\s*\{\s*crate_name:\s*"([^"]+)",\s*'
    r'route:\s*"([^"]+)",\s*method:\s*"([^"]+)",\s*'
    r'handler:\s*"([^"]+)",\s*behavior:\s*"([^"]+)"\s*,?\s*\}'
)


def load_behavior_spec() -> dict:
    """返回 {(METHOD, normalized_path): [(behavior, concrete_route), ...]}（FIFO）；spec 缺失返回空表。

    spec 里的 handler 名是「测试名后缀」而非真实路由 handler（如 oauth_1）、
    不能用于匹配；用 (method, 归一路径) 匹配，实测 45/45 命中。存在两条 spec
    归一到同一 URI 的情形（cipher list count/1 与 count/10 → 同一
    /page/test-id/count/test-id），用列表按生成顺序 FIFO 分配，不互相覆盖。
    concrete_route 保留 spec 里的真实数字/query，供生成可执行的 .uri() 使用
    （字符串 test-id 落到 Path<i64> 会 400 假红）。
    """
    if not SPEC_PATH.exists():
        print(f"WARN: behavior spec not found at {SPEC_PATH}; generating route_exists only", file=sys.stderr)
        return {}
    source = SPEC_PATH.read_text(encoding="utf-8")
    spec: dict = {}
    for crate, route, method, _handler, behavior in SPEC_ENTRY_RE.findall(source):
        normalized = re.sub(r'\{[^}]+\}', 'test-id', route)
        # spec 中的具体示例段（如 /page/1/count/1）对应生成物里的占位归一化
        # 路径（/page/test-id/count/test-id）；query string 亦不参与 .uri() 生成。
        normalized = normalized.split('?', 1)[0]
        normalized = re.sub(r'/(?<!test-id)\d+(?=/|$)', '/test-id', normalized)
        key = (method.upper(), normalized)
        spec.setdefault(key, []).append((behavior, route))
    return spec


def load_report() -> dict:
    report_path = REPORT_PATH
    if not report_path.exists():
        if ARCHIVE_REPORT_PATH.exists():
            report_path = ARCHIVE_REPORT_PATH
    if not report_path.exists():
        print(
            f"FATAL: parity report not found at {REPORT_PATH} nor {ARCHIVE_REPORT_PATH}",
            file=sys.stderr,
        )
        sys.exit(1)
    with open(report_path, encoding="utf-8") as f:
        report = json.load(f)
    # 归档件首行带 _note 说明来源；它是元数据，不是接口映射，读后剔除，
    # 避免下游把 "_note" 当成一个接口路径去解析。
    report.pop("_note", None)
    return report


def find_rs_files(crate_dir: Path) -> List[Path]:
    src = crate_dir / "src"
    if not src.is_dir():
        return []
    result = []
    for root, _dirs, files in os.walk(str(src)):
        for fn in files:
            if fn.endswith(".rs"):
                result.append(Path(root) / fn)
    return sorted(result)


UNRESOLVED_ROUTES: List[Tuple[Path, str]] = []


def _slice_top_arg(text: str, start: int):
    """Return (end_index_of_arg, index_of_call_close) for .route( first arg."""
    depth = 1
    i = start
    end = -1
    in_str = False
    esc = False
    while i < len(text):
        c = text[i]
        if in_str:
            if esc:
                esc = False
            elif c == "\\":
                esc = True
            elif c == '"':
                in_str = False
        else:
            if c == '"':
                in_str = True
            elif c in "([{":
                depth += 1
            elif c in ")]}":
                depth -= 1
                if depth == 0:
                    return (i, i)
            elif c == "," and depth == 1:
                end = i
                break
        i += 1
    if end == -1:
        return (-1, -1)
    j = end + 1
    depth = 1
    in_str = False
    esc = False
    while j < len(text):
        c = text[j]
        if in_str:
            if esc:
                esc = False
            elif c == "\\":
                esc = True
            elif c == '"':
                in_str = False
        else:
            if c == '"':
                in_str = True
            elif c == "(":
                depth += 1
            elif c == ")":
                depth -= 1
                if depth == 0:
                    return (end, j)
        j += 1
    return (end, -1)


def extract_routes_from_crate(crate_dir: Path) -> List[Tuple[str, str, str]]:
    r"""Return [(handler_name, method, path), ...] for all .route(...) in crate.

    R219：逐字移植 generate_handler_tests.extract_routes 的权威扫描骨架——首参按
    表达式解析（字面量 / &fmt / format! / 常量 / 局部绑定 / 跨行），handler 取
    (?:\w+::)*(\w+) 纯名；解析不了的单条进 UNRESOLVED_ROUTES 由 main 点名退出，
    绝不静默 SKIPPED。保留下游依赖的 (handler, method, path) 顺序与去重语义。
    """
    routes: List[Tuple[str, str, str]] = []
    seen = set()
    for rs_file in find_rs_files(crate_dir):
        try:
            text = rs_file.read_text(encoding="utf-8")
        except Exception:
            continue
        text_flat = re.sub(r'\s+', ' ', strip_rust_comments(strip_cfg_test_blocks(text)))
        masked = _mask_strings(text_flat)
        for m in re.finditer(r"\.route\s*\(", masked):
            end, call_close = _slice_top_arg(text_flat, m.end())
            if end == -1 or call_close == -1:
                continue
            path_expr = text_flat[m.end():end]
            path = resolve_route_path(text_flat, path_expr, m.start())
            if path is None:
                path = _fallback_path_from_expr(path_expr)
                if path is None:
                    UNRESOLVED_ROUTES.append((rs_file, path_expr.strip()))
                    continue
            for mm in METHOD_HANDLER_RE.finditer(text_flat[end + 1:call_close]):
                handler = mm.group(2)
                if handler in ('closure', 'async', 'move', 'crate', 'u2'):
                    continue
                key = (handler, mm.group(1).upper(), path)
                if key not in seen:
                    seen.add(key)
                    routes.append(key)
    return routes


def find_router_fn(crate_dir: Path) -> Optional[Tuple[str, str, bool]]:
    """Find the name and params of the public router() function in the crate."""
    rs_files = find_rs_files(crate_dir)
    lib_files = [f for f in rs_files if f.name == "lib.rs"]
    other_files = [f for f in rs_files if f.name != "lib.rs"]

    def search(files):
        best = None
        for rs_file in files:
            try:
                text = rs_file.read_text(encoding="utf-8", errors="replace")
            except Exception:
                continue
            for m in ROUTER_FN_RE.finditer(strip_rust_comments(text)):
                fn_name = m.group(2)
                is_async = m.group(1) is not None
                params = m.group(3).strip()
                if best is None:
                    best = (fn_name, params, is_async)
                if fn_name == "router":
                    return (fn_name, params, is_async)
        return best

    result = search(lib_files)
    if result is None:
        result = search(other_files)
    return result


def rust_safe_name(s: str) -> str:
    """Convert a string to a valid Rust identifier suffix."""
    s = re.sub(r'[^a-zA-Z0-9]', '_', s)
    s = re.sub(r'_+', '_', s).strip('_')
    if s and s[0].isdigit():
        s = '_' + s
    return s[:80]


def generate_route_test(
    legacy_mod: str,
    rust_crate: str,
    handler: str,
    method: str,
    path: str,
    router_fn: Optional[str],
    is_async_router: bool = False,
) -> str:
    """Generate one #[tokio::test] fn for a single route."""
    # Use crate+handler to guarantee uniqueness across crates
    test_name = f"parity__{rust_safe_name(rust_crate)}__{rust_safe_name(handler)}"
    rust_path = path.replace('\\', '\\\\').replace('"', '\\"')
    # Escape { } for Rust format strings inside format!()
    rust_path_fmt = rust_path.replace('{', '{{').replace('}', '}}')
    request_path = re.sub(r'\{[^}]+\}', 'test-id', path)

    if router_fn:
        router_expr = f"oa4rust::{rust_crate}::{router_fn}(shared::testing::test_pool())"
    else:
        router_expr = f"oa4rust::{rust_crate}::router(shared::testing::test_pool())"

    method_upper = method.upper()

    # Async routers: the router() fn returns a Future that must be .await-ed
    if is_async_router:
        return f"""    #[tokio::test]
    async fn {test_name}() {{
        if !is_db_available().await {{ return; }}
        let router = {router_expr}.await;
        let response = router
            .oneshot(
                axum::http::Request::builder()
                    .uri(\"{request_path}\")
                    .method(axum::http::Method::{method_upper})
                    .body(axum::body::Body::empty())
                    .expect(\"build request\"),
            )
            .await
            .expect(\"oneshot dispatch\");
        assert_ne!(
            response.status(),
            axum::http::StatusCode::NOT_FOUND,
            \"parity: route missing on {rust_crate}: {rust_path_fmt} ({method_upper})\"
        );
    }}"""
    else:
        # Sync routers: router() returns Router directly
        return f"""    #[tokio::test]
    async fn {test_name}() {{
        let router = {router_expr};
        let response = router
            .oneshot(
                axum::http::Request::builder()
                    .uri(\"{request_path}\")
                    .method(axum::http::Method::{method_upper})
                    .body(axum::body::Body::empty())
                    .expect(\"build request\"),
            )
            .await
            .expect(\"oneshot dispatch\");
        assert_ne!(
            response.status(),
            axum::http::StatusCode::NOT_FOUND,
            \"parity: route missing on {rust_crate}: {rust_path_fmt} ({method_upper})\"
        );
    }}"""


def generate_crate_block(
    legacy_mod: str,
    rust_crate: str,
    routes: List[Tuple[str, str, str]],
    router_fn: Optional[str],
    router_params: str,
    is_async_router: bool = False,
    behavior_spec: Optional[dict] = None,
) -> Tuple[str, int, int]:
    """Generate the test block for one crate. Returns (code_str, route_count, test_count)."""
    if not routes:
        return "", 0, 0

    lines: List[str] = []
    async_tag = " async" if is_async_router else ""
    lines.append(f"    // ── {legacy_mod} → {rust_crate} ({len(routes)} routes{async_tag}) ──")

    # Deduplicate test names: same handler can serve multiple routes.
    # Track {base_name: count} and append _<n> for duplicates.
    name_counts: Dict[str, int] = {}
    emitted = 0
    spec = behavior_spec or {}

    for handler, method, path in sorted(routes, key=lambda r: (r[2], r[1], r[0])):
        base = f"parity__{rust_safe_name(rust_crate)}__{rust_safe_name(handler)}"
        if base in name_counts:
            name_counts[base] += 1
            test_name = f"{base}_{name_counts[base]}"
        else:
            name_counts[base] = 0
            test_name = base

        request_path = re.sub(r'\{[^}]+\}', 'test-id', path)
        matches = spec.get((method.upper(), request_path), [])
        behavior, concrete_route = matches.pop(0) if matches else ("route_exists", None)
        test_code = generate_route_test_single(
            rust_crate, test_name, method, path, router_fn, router_params, is_async_router,
            behavior, concrete_route,
        )
        if test_code is not None:
            lines.append(test_code)
            # skipped 路由只产出注释，不计入 Tests 计数（文件头不能谎报条数）
            if not test_code.lstrip().startswith("// skipped:"):
                emitted += 1

    lines.append("")
    return "\n".join(lines), len(routes), emitted


# Characters that are invalid in an HTTP request-target and would make
# http::Request::builder().uri(...) fail with InvalidUriChar. Route templates
# may legitimately contain `{param}` placeholders, so the check runs on the
# concrete request path (placeholders already substituted).
INVALID_URI_CHARS_RE = re.compile(r'[\s"<>\\^`|\x00-\x1f]')


def generate_route_test_single(
    rust_crate: str,
    test_name: str,
    method: str,
    path: str,
    router_fn: Optional[str],
    router_params: str,
    is_async_router: bool,
    behavior: str = "route_exists",
    concrete_route: Optional[str] = None,
) -> Optional[str]:
    """Generate one #[tokio::test] fn (test_name is pre-computed, guaranteed unique).

    Returns None when the route cannot be exercised over oneshot (e.g. the
    concrete request path contains characters that are invalid in a URI).
    """
    rust_path = path.replace('\\', '\\\\').replace('"', '\\"')
    rust_path_fmt = rust_path.replace('{', '{{').replace('}', '}}')
    # C1：命中 spec 时优先使用 spec 里的真实数字路径（如 /page/1/count/1），
    # 否则归一化的字符串 test-id 会让 handler 的 Path<i64> 解析失败返回 400。
    request_path = concrete_route if concrete_route else re.sub(r'\{[^}]+\}', 'test-id', path)

    if INVALID_URI_CHARS_RE.search(request_path):
        return (
            f"    // skipped: request path not representable as a URI "
            f"(parity quirk): {rust_path_fmt} ({method.upper()})\n"
        )

    if router_fn:
        router_expr = f"oa4rust::{rust_crate}::{router_fn}({build_args(router_params)})"
    else:
        router_expr = f"oa4rust::{rust_crate}::router({build_args(router_params)})"

    method_upper = method.upper()

    # Existence contract: a truly unwired route yields axum's fallback 404 with
    # an EMPTY body. A wired handler may legitimately answer 404 for an unknown
    # resource (AppError::NotFound renders the error envelope), so a 404
    # with a non-empty body counts as "route exists".
    existence_check = f"""let (parts, body) = response.into_parts();
        let bytes = axum::body::to_bytes(body, usize::MAX)
            .await
            .expect("read parity body");
        assert!(
            parts.status != StatusCode::NOT_FOUND || !bytes.is_empty(),
            \"parity: route missing on {rust_crate}: {rust_path_fmt} ({method_upper})\"
        );"""

    if behavior != "route_exists":
        # C1：命中 spec 的路由直接生成带 behavior 的 parity_test!（宏自身产出
        # #[tokio::test] 函数），不包一层 wrapper，避免嵌套 #[test]。
        # forbidden_without_permission 必须用非 admin 会话（migration 007 把
        # person-admin 绑定到 role-admin，用它永远拿不到 403）。
        session_person = (
            "parity-probe"
            if behavior == "forbidden_without_permission"
            else "person-admin"
        )
        return f"""    parity_test!(
        crate: {rust_crate},
        router_fn: {router_fn or "router"},
        route: "{request_path}",
        method: {method_upper},
        handler: {rust_safe_name(handler_name_from_test(test_name))},
        test_name: {test_name},
        behavior: "{behavior}",
        session: shared::testing::test_session("{session_person}"),
        router_args: ({build_args(router_params)}),
        body: String::new(),
    );"""
    if is_async_router:
        # Async router 不走 parity_test!，沿用原形态 + 内联 behavior 断言所需 body 展开。
        # C1 的 45 条均落在同步 router crate，此分支保持零回归。
        return f"""    #[tokio::test]
    async fn {test_name}() {{
        if !is_db_available().await {{ return; }}
        let router = {router_expr}.await;
        let response = router
            .oneshot(
                axum::http::Request::builder()
                    .uri(\"{request_path}\")
                    .method(axum::http::Method::{method_upper})
                    .body(axum::body::Body::empty())
                    .expect(\"build request\"),
            )
            .await
            .expect(\"oneshot dispatch\");
        {existence_check}
    }}"""

    return f"""    #[tokio::test]
    async fn {test_name}() {{
        let router = {router_expr};
        let response = router
            .oneshot(
                axum::http::Request::builder()
                    .uri(\"{request_path}\")
                    .method(axum::http::Method::{method_upper})
                    .body(axum::body::Body::empty())
                    .expect(\"build request\"),
            )
            .await
            .expect(\"oneshot dispatch\");
        {existence_check}
    }}"""


def build_args(params_str: str) -> str:
    """Build argument list for router() call from parsed param names and types."""
    if not params_str.strip():
        return ""
    args = []
    for raw in params_str.split(","):
        raw = raw.strip()
        if not raw:
            continue
        parts = raw.split(":", 1)
        name = parts[0].strip()
        typ = parts[1].strip() if len(parts) > 1 else ""
        if "DatabaseConnection" in typ:
            # sea-orm 连接参数：懒连接不可达库（路由存在性测试无需真库）
            args.append("shared::testing::mock_db().await")
        elif "Option" in typ and ("Pool" in typ or "pool" in typ.lower()):
            args.append(f"Some(shared::testing::test_pool())")
        elif name == "pool" or "Pool" in typ:
            args.append("shared::testing::test_pool()")
        elif name == "session_manager" or "SessionManager" in typ:
            args.append("shared::SessionManager::new()")
        elif name == "rate_limiter" or "RateLimiter" in typ:
            args.append("shared::RateLimiter::new()")
        else:
            args.append("/* unknown param: " + name + " */")
    return ", ".join(args)


def handler_name_from_test(test_name: str) -> str:
    """从 parity__<crate>__<handler>[_n] 测试名中取回 handler 名（仅用于诊断）。"""
    parts = test_name.split("__")
    return parts[2] if len(parts) >= 3 else test_name


def build_header(total_crates: int, total_routes: int, total_tests: int) -> str:
    return f"""// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// AUTO-GENERATED by scripts/generate_parity_tests.py — DO NOT EDIT.
//
// Parity regression suite (Phase 4 U4.1).
//
// For each 接口路径注解 mapped in docs/audits/interface-alignment-report.json,
// this file contains a test that verifies the the corresponding Rust axum route
// is registered on the crate's Router.  A NOT_FOUND (404) response means the
// route is missing from the Rust implementation — a parity gap.
//
// Crates: {total_crates}   Routes: {total_routes}   Tests: {total_tests}

use axum::http::StatusCode;
use tower::util::ServiceExt;

"""


def main() -> None:
    report = load_report()
    module_comparison = report.get("module_comparison", [])
    behavior_spec = load_behavior_spec()

    module_blocks: List[str] = []
    total_crates = 0
    total_routes = 0
    total_tests = 0
    missing_crates: List[str] = []

    for entry in module_comparison:
        legacy_mod = entry.get("legacy_mod", "")
        rust_crate = entry.get("rust_crate", "")
        if not rust_crate:
            continue

        crate_dir = CRATES_DIR / rust_crate
        if not crate_dir.is_dir():
            missing_crates.append(rust_crate)
            continue

        total_crates += 1
        routes = extract_routes_from_crate(crate_dir)
        router_info = find_router_fn(crate_dir)
        if router_info:
            router_fn, router_params, is_async = router_info
        else:
            router_fn, router_params, is_async = None, "", False

        if routes:
            block, route_count, test_count = generate_crate_block(
                legacy_mod, rust_crate, routes, router_fn, router_params, is_async,
                behavior_spec,
            )
            module_blocks.append(block)
            total_routes += route_count
            total_tests += test_count

    header = build_header(total_crates, total_routes, total_tests)
    body = "\n".join(module_blocks)
    footer = f"""
// ──────────────────────────────────────────────────────────────────────────────
// Parity count sanity check
// ──────────────────────────────────────────────────────────────────────────────
#[test]
fn parity_generated_test_count() {{
    assert!({total_tests} > 0, "no parity tests generated — check the Python script output");
}}
"""
    content = header + body + footer

    OUTPUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    # 固定 LF：门禁按字节比对，Windows 默认 CRLF 会造成纯噪声漂移
    with open(OUTPUT_PATH, "w", encoding="utf-8", newline="\n") as f:
        f.write(content)

    print(f"Wrote: {OUTPUT_PATH}")
    print(f"  Java modules in report : {len(module_comparison)}")
    print(f"  Rust crates scanned    : {total_crates}")
    if missing_crates:
        print(f"  Missing crate dirs     : {missing_crates}")
    print(f"  Total routes found     : {total_routes}")
    print(f"  Tests generated        : {total_tests}")
    print(f"  Behavior specs loaded  : {len(behavior_spec)}")
    print()
    print("Per-crate breakdown:")
    for entry in module_comparison:
        rc = entry.get("rust_crate", "")
        crate_dir = CRATES_DIR / rc
        if crate_dir.is_dir():
            routes = extract_routes_from_crate(crate_dir)
            print(f"  {rc:42s}  {len(routes):4d} routes")


if __name__ == "__main__":
    main()
    if UNRESOLVED_ROUTES:
        print("FATAL: unresolved route first-args (no silent skip):", file=sys.stderr)
        for rs_file, expr in UNRESOLVED_ROUTES:
            print(f"  {rs_file.as_posix()}: {expr}", file=sys.stderr)
        raise SystemExit(2)
