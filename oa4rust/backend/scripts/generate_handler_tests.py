#!/usr/bin/env python3
# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""
Generate unit tests for all pub async fn handlers in oa4rust crates.

Approach: For each handler, generates a test that calls it through the crate's
router via oneshot(). This works for ALL handlers regardless of whether they're
re-exported from the crate root.

The script also reads routes.rs to map handler names to URL paths.
"""

import os
import re
import shutil
import subprocess
import sys
import argparse
from typing import List, Tuple, Dict, Optional

BACKEND_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), '..'))


def resolve_rustfmt() -> Optional[str]:
    """按 rust-toolchain.toml 解析 rustfmt，而不是取 PATH 上的任意版本。

    开发机 PATH 上的 rustfmt 可能是与 CI 不同的 stable（实测 1.10 vs 1.98.1
    自带的 1.9），换行/排版策略不同，生成物会随机器漂移。`rustup which`
    在 backend 目录下会按 rust-toolchain.toml 选工具链。
    """
    rustup = shutil.which("rustup")
    if rustup:
        proc = subprocess.run(
            [rustup, "which", "rustfmt"],
            cwd=BACKEND_DIR,
            capture_output=True,
            text=True,
        )
        if proc.returncode == 0 and proc.stdout.strip():
            return proc.stdout.strip()
    return shutil.which("rustfmt")


def run_rustfmt(path):
    """生成物直接过 rustfmt（与 `cargo fmt --all -- --check` 同一工具链）。

    O13：生成器产出的长行若不过 rustfmt，会和 CI 的格式化门禁互相打架——
    `cargo fmt --check` 要求换行，regen 期望逐字相等，两者不可能同时绿。
    """
    exe = resolve_rustfmt()
    if not exe:
        print("WARN: rustfmt 不在 PATH，跳过生成物格式化（提交前请手动跑 cargo fmt）")
        return
    subprocess.run(
        [exe, "--edition", "2024", str(path)],
        check=True,
        capture_output=True,
    )

CRATES_DIR = os.path.join(BACKEND_DIR, 'crates')
# shared_db / shared_testkit：纯转发 crate，handler 全部不可直接访问（没有可生成
# 的真实用例）。不新增只有 SKIPPED 注释的空壳产物；已有的空壳属既成基线，
# 删除它们会迫使下调 MIN_FILES，留给后续专项。
EXCLUDE_CRATES = {'mcp_server', 'openapi', 'shared_db', 'shared_testkit'}

# ── 测试入口形态配置 ─────────────────────────────────────────────────────────
# 路由注册测试要调用 crate 的路由入口。默认是 `crate::router(pool)`（router 只
# 接收 deadpool_postgres::Pool）。其它形态必须在本表登记：**新增 crate 必须
# 在此登记入口形态**，否则重生成后的 tests_generated.rs 会编译失败——生成物
# 不允许再靠人工补丁修正（O14 的教训）。
#
# kind 取值：
#   pool        let pool = shared::testing::test_pool();
#               crate::router(pool)
#   db          let db = shared::testing::mock_db().await;
#               crate::router(db)
#   db_pool     let db = shared::testing::mock_db().await;
#               crate::router(db, shared::testing::mock_pool())
#   pool_db     let pool = shared::testing::test_pool();
#               crate::router(pool, shared::testing::mock_db().await)
#   test_router let pool = shared::testing::test_pool();
#               crate::test_router(pool)   # router 需要 rate_limiter/session 等额外依赖
#   ws          crate::ws_route(dead_pool())
#   signature_route
#               crate::signature_route(crate::PdfSignatureService)
#               # 路由入口带泛型 state（无 router(pool) 形态）
#   pool_session
#               let pool = shared::testing::test_pool();
#               crate::router(pool, shared::SessionManager::new())
#               # router 额外要共享 SessionManager（会话与 auth 互认）
ROUTER_ENTRY_KINDS: Dict[str, str] = {
    # router(db: DatabaseConnection)
    'ai_core_entity': 'db',
    'attendance_core_entity': 'db',
    'bbs_core_entity': 'db',
    'calendar_core_entity': 'db',
    'correlation_core_entity': 'db',
    'file_core_entity': 'db',
    'general_core_entity': 'db',
    'hotpic_core_entity': 'db',
    'jpush_core_entity': 'db',
    'message_core_entity': 'db',
    'mind_core_entity': 'db',
    'organization_core_entity': 'db',
    'portal_core_entity': 'db',
    'processplatform_core_entity': 'db',
    'query_express': 'db',
    # router(db, pool)
    'cms_core_entity': 'db_pool',
    'meeting_core_entity': 'db_pool',
    # router(pool, db)
    'cms_express': 'pool_db',
    # router 需要额外依赖（test_router 是 crate 提供的测试入口）
    'auth': 'test_router',
    'program_center_core_entity': 'test_router',
    # WebSocket 路由
    'realtime': 'ws',
    # 路由入口签名是 signature_route(service)，没有 router(pool)
    'signature': 'signature_route',
    # router(pool, session_manager)：会话需与 auth 登录态互认
    'personal': 'pool_session',
    # shared 自身的测试在 crate 内部编译：路径用 crate::，router 是模块内函数
    'shared': 'self_pool',
    # C7 之后 router 归 shared_http，产物也归它（shared 只是转发 facade）。
    'shared_http': 'self_pool',
}
DEFAULT_ENTRY_KIND = 'pool'


def entry_lines(kind: str) -> str:
    """返回构造 `let app = ...;` 的代码片段（含前置换行，已缩进）。"""
    if kind == 'self_pool':
        # 生成物在 crate 自身内部编译：`shared::` 自引用无法解析，必须用
        # `crate::`；测试基建经 crate::testing 的 cfg(test) re-export 进来；
        # 且路由入口是模块 `router` 里的函数 `router`，不是根上的 router。
        return ('        let pool = crate::testing::test_pool();\n'
                '        let app = crate::router::router(pool);')
    if kind == 'pool':
        return ('        let pool = shared::testing::test_pool();\n'
                '        let app = crate::router(pool);')
    if kind == 'db':
        return ('        let db = shared::testing::mock_db().await;\n'
                '        let app = crate::router(db);')
    if kind == 'db_pool':
        return ('        let db = shared::testing::mock_db().await;\n'
                '        let app = crate::router(db, shared::testing::mock_pool());')
    if kind == 'pool_db':
        return ('        let pool = shared::testing::test_pool();\n'
                '        let app = crate::router(pool, shared::testing::mock_db().await);')
    if kind == 'test_router':
        return ('        let pool = shared::testing::test_pool();\n'
                '        let app = crate::test_router(pool);')
    if kind == 'ws':
        return '        let app = crate::ws_route(dead_pool());'
    if kind == 'signature_route':
        return ('        let app = crate::signature_route(crate::PdfSignatureService);')
    if kind == 'pool_session':
        return ('        let pool = shared::testing::test_pool();\n'
                '        let app = crate::router(pool, shared::SessionManager::new());')
    raise ValueError(f'未知的 ROUTER_ENTRY_KINDS 取值: {kind}')


def find_all_rs_files(crate_dir: str) -> List[str]:
    """Recursively find all .rs files under crate_dir/src/."""
    src_dir = os.path.join(crate_dir, 'src')
    if not os.path.isdir(src_dir):
        return []
    result = []
    for root, dirs, files in os.walk(src_dir):
        for f in files:
            if f.endswith('.rs'):
                result.append(os.path.join(root, f))
    return sorted(result)


def extract_handlers(rs_files: List[str]) -> List[Tuple[str, str, List[str]]]:
    """Extract pub async fn handlers from Rust source files.
    
    Returns list of (handler_name, full_signature_line, param_list).
    """
    handlers = []
    pattern = re.compile(r'^\s*pub\s+async\s+fn\s+(\w+)\s*\(', re.MULTILINE)
    
    for filepath in rs_files:
        try:
            with open(filepath, 'r', encoding='utf-8') as f:
                content = f.read()
        except Exception as e:
            print(f'  WARNING: Could not read {filepath}: {e}', file=sys.stderr)
            continue
        
        for m in pattern.finditer(content):
            handler_name = m.group(1)
            if handler_name.startswith('test_'):
                continue
            
            start = m.start()
            paren_depth = 0
            paren_start = None
            for i in range(m.start(), len(content)):
                if content[i] == '(':
                    if paren_depth == 0:
                        paren_start = i
                    paren_depth += 1
                elif content[i] == ')':
                    paren_depth -= 1
                    if paren_depth == 0:
                        param_section = content[paren_start+1:i]
                        break
            else:
                continue
            
            params = parse_params(param_section)
            handlers.append((handler_name, content[m.start():m.start()+200], params))
    
    return handlers


def parse_params(param_section: str) -> List[str]:
    """Parse function parameters into raw parameter strings."""
    params = []
    depth_paren = 0
    depth_angle = 0
    current = ''
    for ch in param_section:
        if ch == '(':
            depth_paren += 1
            current += ch
        elif ch == ')':
            depth_paren -= 1
            current += ch
        elif ch == '<':
            depth_angle += 1
            current += ch
        elif ch == '>':
            depth_angle -= 1
            current += ch
        elif ch == ',' and depth_paren == 0 and depth_angle == 0:
            params.append(current.strip())
            current = ''
        else:
            current += ch
    if current.strip():
        params.append(current.strip())
    
    result = []
    for p in params:
        p = p.strip()
        if p in ('self', '&self', '&mut self'):
            continue
        result.append(p)
    return result


ROUTE_UNRESOLVED: List[Tuple[str, str]] = []


def strip_rust_comments(text: str) -> str:
    """剥离 Rust 注释（行注释与块注释），保留字符串/字符字面量。"""
    out = []
    i, n = 0, len(text)
    in_str = False
    in_char = False
    while i < n:
        c = text[i]
        two = text[i:i + 2]
        if in_str:
            out.append(c)
            if c == "\\" and i + 1 < n:
                out.append(text[i + 1])
                i += 2
                continue
            if c == '"':
                in_str = False
            i += 1
            continue
        if in_char:
            out.append(c)
            if c == "\\" and i + 1 < n:
                out.append(text[i + 1])
                i += 2
                continue
            if c == "'":
                in_char = False
            i += 1
            continue
        if c == "/":
            if two == "//":
                j = i + 2
                while j < n and text[j] != "\n":
                    j += 1
                i = j
                continue
            if two == "/*":
                j = i + 2
                while j + 1 < n and not (text[j] == "*" and text[j + 1] == "/"):
                    j += 1
                i = j + 2 if j + 1 < n else n
                out.append(" ")
                continue
            out.append(c)
            i += 1
            continue
        if c == '"':
            in_str = True
            out.append(c)
            i += 1
            continue
        if c == "'":
            if i + 1 < n and text[i + 1] == "\\":
                in_char = True
            elif i + 2 < n and text[i + 2] == "'":
                in_char = True
            out.append(c)
            i += 1
            continue
        out.append(c)
        i += 1
    return "".join(out)


def _mask_strings(s: str) -> str:
    """把字符串/字符字面量内容替换为同长空格，仅用于定位真正的 .route 站点。"""
    out = list(s)
    i = 0
    n = len(s)
    while i < n:
        c = s[i]
        if c == '"':
            out[i] = " "
            i += 1
            while i < n:
                if s[i] == "\\":
                    out[i] = " "
                    if i + 1 < n:
                        out[i + 1] = " "
                    i += 2
                    continue
                if s[i] == '"':
                    out[i] = " "
                    i += 1
                    break
                out[i] = " "
                i += 1
            continue
        i += 1
    return "".join(out)


def _normalize_legacy_path(class_path: str, method_path: str) -> str:
    """复刻 bbs 的 u2::normalize_legacy_path：去空段 + 去相邻重复段。"""
    raw = f"{class_path}/{method_path}"
    segs = []
    for seg in raw.split("/"):
        if not seg:
            continue
        if segs and segs[-1] == seg:
            continue
        segs.append(seg)
    return "/".join(segs)


def _find_binding(text: str, name: str, before: int):
    """在 before 之前找最后一个 let/const name = 字符串字面量 绑定。"""
    pat = re.compile(
        r"\b(?:let|const)\s+" + re.escape(name) + r"\s*(?::\s*&?(?:str|String)\s*)?=\s*\"((?:[^\"\\]|\\.)*)\""
    )
    val = None
    for m in pat.finditer(text[:before]):
        val = m.group(1)
    return val


def _find_const(text: str, name: str):
    """全文件查找 const/static name: &str = 字符串字面量。"""
    pat = re.compile(
        r"\b(?:pub(?:\(\w+\))?\s+)?(?:const|static)\s+"
        + re.escape(name)
        + r"\s*:\s*&(?:\'[^\']+\s+)?str\s*=\s*\"((?:[^\"\\]|\\.)*)\""
    )
    m = pat.search(text)
    return m.group(1) if m else None


def _split_top_level_args(s: str):
    args = []
    cur = []
    depth = 0
    in_str = False
    esc = False
    for c in s:
        if in_str:
            cur.append(c)
            if esc:
                esc = False
            elif c == "\\":
                esc = True
            elif c == '"':
                in_str = False
            continue
        if c == '"':
            in_str = True
            cur.append(c)
        elif c in "([{":
            depth += 1
            cur.append(c)
        elif c in ")]}":
            depth -= 1
            cur.append(c)
        elif c == "," and depth == 0:
            args.append("".join(cur).strip())
            cur = []
        else:
            cur.append(c)
    if cur:
        args.append("".join(cur).strip())
    return args


def _resolve_format_template(tmpl: str, args, text: str, before: int):
    """展开 format! 模板：双花括号是字面花括号，单花括号是插值；解不出返回 None。"""
    out = []
    arg_idx = 0
    i = 0
    while i < len(tmpl):
        c = tmpl[i]
        if c == "{":
            if i + 1 < len(tmpl) and tmpl[i + 1] == "{":
                out.append("{")
                i += 2
                continue
            j = tmpl.find("}", i + 1)
            if j == -1:
                return None
            key = tmpl[i + 1:j].strip()
            if key == "":
                if arg_idx >= len(args):
                    return None
                val = _resolve_value(args[arg_idx], text, before)
                arg_idx += 1
            else:
                val = _resolve_value(key, text, before)
            if val is None:
                return None
            out.append(val)
            i = j + 1
        elif c == "}":
            if i + 1 < len(tmpl) and tmpl[i + 1] == "}":
                out.append("}")
                i += 2
                continue
            return None
        else:
            out.append(c)
            i += 1
    return "".join(out)


def _resolve_value(expr: str, text: str, before: int):
    """把表达式解析成字符串常量：字面量 / 常量名 / 简单 let 绑定。"""
    expr = expr.strip()
    m = re.fullmatch(r'"((?:[^"\\]|\\.)*)"', expr)
    if m:
        return m.group(1)
    if re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", expr):
        val = _find_const(text, expr)
        if val is not None:
            return val
        return _find_binding(text, expr, before)
    return None


def resolve_route_path(text: str, expr: str, before: int):
    """把 .route() 首参表达式解析成真实 URI（O16 同 gen_mcp_tools/gen_openapi_paths）。

    支持字面量 / &fmt("rel")（API_BASE + normalize_legacy_path）/ format!("{p}/...")
    （局部 let 绑定）/ 常量名；解析不了返回 None，由 extract_routes 兜底或点名。
    """
    expr = expr.strip()
    m = re.fullmatch(r'"((?:[^"\\]|\\.)*)"', expr)
    if m:
        return m.group(1)

    m = re.fullmatch(r'&?\s*fmt\s*\(\s*"((?:[^"\\]|\\.)*)"\s*\)', expr)
    if m:
        base = _find_const(text, "API_BASE")
        if base is None:
            return None
        return "/" + _normalize_legacy_path(base, m.group(1))

    m = re.fullmatch(
        r'&?\s*format!\s*\(\s*"((?:[^"\\]|\\.)*)"\s*(?:,\s*(.*?))?\s*\)\s*(?:\.(?:as_str|to_string)\s*\(\s*\))?\s*',
        expr,
        re.S,
    )
    if m:
        args = _split_top_level_args(m.group(2)) if m.group(2) else []
        return _resolve_format_template(m.group(1), args, text, before)

    return _resolve_value(expr, text, before)


def _fallback_path_from_expr(expr: str):
    """表达式严格解不出时的兜底：取首个字符串字面量内容（去双花括号转义）。"""
    m = re.search(r'"((?:[^"\\]|\\.)*)"', expr)
    if not m:
        return None
    return m.group(1).replace('{{', '{').replace('}}', '}')


def extract_routes(crate_dir: str) -> Dict[str, Tuple[str, str]]:
    """Extract handler_name -> (http_method, route_path) mapping from all .rs files.

    R218：首参按表达式解析（字面量 / &fmt / format! / 常量 / 局部绑定，O16 口径），
    不再强制双引号字面量。R215 纯 handler 名捕获与 R217 跨行空白容忍逐字保留。
    解析不出字符串内容者记入 ROUTE_UNRESOLVED，由 main 点名失败退出，绝不静默 SKIPPED。
    """
    rs_files = find_all_rs_files(crate_dir)
    routes: Dict[str, Tuple[str, str]] = {}
    method_re = re.compile(r'\b(get|post|put|delete|patch|head|options)\s*\(\s*(?:\w+::)*(\w+)')

    for rs_file in rs_files:
        try:
            with open(rs_file, 'r', encoding='utf-8') as f:
                content = f.read()
        except Exception:
            continue

        text = strip_rust_comments(content)
        text_flat = re.sub(r'\s+', ' ', text)
        masked = _mask_strings(text_flat)

        for m in re.finditer(r"\.route\s*\(", masked):
            start = m.end()
            depth = 1
            i = start
            end = -1
            in_str = False
            esc = False
            while i < len(text_flat):
                c = text_flat[i]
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
                            end = i
                            break
                    elif c == "," and depth == 1:
                        end = i
                        break
                i += 1
            if end == -1:
                continue
            path_expr = text_flat[start:end]
            path = resolve_route_path(text_flat, path_expr, m.start())
            if path is None:
                path = _fallback_path_from_expr(path_expr)
                if path is None:
                    ROUTE_UNRESOLVED.append((rs_file, path_expr.strip()))
                    continue

            j = end + 1
            depth = 1
            in_str = False
            esc = False
            while j < len(text_flat):
                c = text_flat[j]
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
                            break
                j += 1
            for mm in method_re.finditer(text_flat[end + 1:j]):
                routes[mm.group(2)] = (mm.group(1).upper(), path)

    return routes


def get_exported_handlers(crate_dir: str) -> set:
    """Get set of handler names that are re-exported from crate root via pub use."""
    lib_rs = os.path.join(crate_dir, 'src', 'lib.rs')
    if not os.path.exists(lib_rs):
        return set()
    try:
        with open(lib_rs, 'r', encoding='utf-8') as f:
            content = f.read()
    except Exception:
        return set()

    exported = set()
    # Match: pub use module::{handler1, handler2, ...};
    for m in re.finditer(r'pub\s+use\s+\w+::\{([^}]+)\}', content):
        names = m.group(1)
        for name in names.split(','):
            name = name.strip().split('as')[0].strip()
            if name:
                exported.add(name)
    return exported


def get_pool_type(params: List[str]) -> str:
    """Determine which pool type to use based on handler params."""
    has_pool = any(re.search(r'Extension\s*<\s*Pool\s*>', p) for p in params)
    has_db = any('Extension<DatabaseConnection>' in p for p in params)
    # 只有「必需」的 Extension<Session...> 才无法构造：axum 在请求没注入时
    # 会给 Option<Extension<...>> 一个 None，router 探针照样能跑。
    # 旧版把可选 Session 也一刀切判成 session，使 100+ 条本可生成的路由
    # 注册测试被写成 SKIPPED，并让产物与生成器逐字比对长期对不上（L354）。
    has_session = any(
        re.search(r'Extension\s*<[^>]*Session', p)
        and not re.search(r'Option\s*<\s*Extension\s*<[^>]*Session', p)
        for p in params
    )
    
    if has_session:
        return 'session'
    if has_db:
        return 'sea_orm'
    if has_pool:
        return 'pool'
    return 'none'


def gen_arg_value(raw_param: str) -> str:
    """Generate the Rust expression to pass as an argument for a parameter."""
    # Extension<Pool>
    if re.search(r'Extension\s*<\s*Pool\s*>', raw_param):
        return 'axum::extract::Extension(shared::testing::test_pool())'
    # Extension<DatabaseConnection>
    if 'Extension<DatabaseConnection>' in raw_param:
        return 'axum::extract::Extension(shared::testing::test_sea_orm_pool().await)'
    # Extension<SessionManager> or any Extension<Session...>
    if re.search(r'Extension\s*<[^>]*Session', raw_param):
        return '/* SKIP: Session param */'
    # Path<T>
    m = re.match(r'Path\s*\((.+?)\)\s*:\s*Path\s*<\s*(.+?)\s*>$', raw_param)
    if m:
        inner = m.group(1).strip()
        ptype = m.group(2).strip()
        inner_val = gen_path_inner(inner, ptype)
        return f'axum::extract::Path({inner_val})'
    # AxumJson<T>
    m = re.match(r'AxumJson\s*\((\w+)\)\s*:\s*AxumJson\s*<\s*(.+?)\s*>$', raw_param)
    if m:
        return 'axum::extract::AxumJson(serde_json::json!({}))'
    # Json<T>
    m = re.match(r'Json\s*\((\w+)\)\s*:\s*Json\s*<\s*(.+?)\s*>$', raw_param)
    if m:
        return 'serde_json::json!({})'
    # Bare type (no extractor)
    m = re.match(r'!?(\w+)\s*:\s*(.+)', raw_param)
    if m:
        ptype = m.group(2).strip()
        by_ref = ptype.startswith('&')
        base = ptype.lstrip('&').strip()
        base = re.sub(r'^mut\s+', '', base)
        val = None
        if base in ('String',):
            val = '"test-value".to_string()'
        elif base in ('str',):
            return '"test-value"'
        elif base in ('i64', 'i32', 'u64', 'u32', 'usize'):
            val = '1'
        elif base == 'bool':
            val = 'true'
        elif base == 'Value':
            val = 'serde_json::json!({})'
        if val is not None:
            return ('&' + val) if by_ref else val

    # 无法构造的参数类型：返回 SKIP 标记，由调用方跳过该用例。
    # 以前这里默认返回 `json!({})`，会给 `&Pool` / 自定义结构体生成类型错误的
    # 直调测试（shared 的 crud_create 就是这么炸的）。
    return '/* SKIP: unresolvable param */'


def gen_path_inner(inner: str, ptype: str) -> str:
    """Generate the inner value of a Path<> argument."""
    # Extract the actual type from Path<T> if needed
    type_match = re.match(r'Path<(.+)>', ptype)
    if type_match:
        ptype = type_match.group(1).strip()

    if inner.startswith('(') and inner.endswith(')'):
        items = [x.strip() for x in inner[1:-1].split(',')]
        # Handle tuple types like (String, i32, i32)
        if ',' in ptype:
            type_parts = [t.strip().strip('()') for t in ptype.split(',')]
        else:
            type_parts = [ptype] * len(items)
        values = []
        for item, tpart in zip(items, type_parts):
            val = gen_path_scalar(item.strip(), tpart)
            # For String types, append .to_string() to convert &str to String
            if tpart == 'String':
                val = f'{val}.to_string()'
            values.append(val)
        return f'({", ".join(values)})'
    else:
        val = gen_path_scalar(inner, ptype)
        if ptype == 'String':
            val = f'{val}.to_string()'
        return val


def has_unresolvable_params(params: List[str]) -> bool:
    """Check if handler has params that can't be directly constructed in tests."""
    for p in params:
        # Query<T> extractors can't be constructed directly
        if re.match(r'Query\s*\(', p):
            return True
        # Json<T> where T is a custom struct (not Value) - can't construct inline
        m = re.match(r'Json\s*\([^)]*\)\s*:\s*Json\s*<\s*(\w+)', p)
        if m:
            tname = m.group(1)
            if tname != 'Value':
                return True
    return False


def generate_test_fn(handler_name: str, routes: Dict[str, Tuple[str, str]], 
                     exported: set, params: List[str], warnings: List[str],
                     can_router: bool = True,
                     entry_kind: str = DEFAULT_ENTRY_KIND) -> Tuple[str, bool]:
    """Generate a test function for a handler.
    
    Uses direct call if handler is re-exported from crate root,
    otherwise uses router-based test.
    """
    pool_type = get_pool_type(params)
    
    if pool_type == 'session':
        return (f'    // SKIPPED: {handler_name} requires Session parameter', True)
    
    is_exported = handler_name in exported
    route_info = routes.get(handler_name)
    
    if is_exported and not has_unresolvable_params(params):
        # Direct call test
        args = []
        for raw_param in params:
            arg = gen_arg_value(raw_param)
            if arg.startswith('/* SKIP'):
                return (f'    // SKIPPED: {handler_name} has unresolvable param', True)
            args.append(arg)
        args_str = ', '.join(args)
        test_code = f'''    #[tokio::test]
    async fn test_{handler_name}() {{
        let _result = crate::{handler_name}({args_str}).await;
    }}
'''
        return (test_code, False)
    elif is_exported:
        # Handler is exported but has unresolvable params (e.g. custom Json struct, Query)
        # Skip with warning
        warnings.append(f'  WARN {handler_name}: exported but has unresolvable params (e.g. custom Json/Query type)')
        return (f'    // SKIPPED: {handler_name} has unresolvable params', True)
    
    elif route_info:
        if not can_router:
            # Can't generate router test without tower dependency
            return (f'    // SKIPPED: {handler_name} requires tower (not available)', True)
        # Router-based test
        method, test_path = route_info
        http_method = method.upper()

        # Replace all /{param} segments with /test-id to avoid string escaping issues
        test_path = re.sub(r'/\{[^}]+\}', '/test-id', test_path)

        test_code = f'''    #[tokio::test]
    async fn test_{handler_name}() {{
{entry_lines(entry_kind)}
        let response = app
            .oneshot(
                Request::builder()
                    .uri("{test_path}")
                    .method("{http_method}")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        if response.status() == StatusCode::NOT_FOUND {{
            // Route-presence probe: an unregistered path hits the axum fallback
            // (empty 404 body); a matched handler may legitimately answer 404
            // (e.g. NotFound for missing row) but always with a JSON envelope.
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap_or_default();
            assert!(!bytes.is_empty(),
                "{handler_name} route should be registered");
        }}
    }}
'''
        return (test_code, False)
    
    else:
        # Handler not in routes and not exported — skip
        if can_router:
            warnings.append(f'  WARN {handler_name}: not in routes.rs and not re-exported')
        return (f'    // SKIPPED: {handler_name} not accessible', True)


def generate_router_test(handler_name: str, routes: Dict[str, Tuple[str, str]], 
                         params: List[str], warnings: List[str]) -> Tuple[str, bool]:
    """Legacy function — delegates to generate_test_fn."""
    # This is kept for compatibility but generate_test_fn now handles both cases
    return generate_test_fn(handler_name, routes, set(), params, warnings)


def gen_path_tuple_value(inner: str, ptype: str) -> str:
    """Generate a test value for a tuple Path parameter."""
    items = [x.strip() for x in inner[1:-1].split(',')]
    type_str = ptype
    tm = re.match(r'Path<\((.+?)\)>', ptype)
    if tm:
        type_str = tm.group(1)
    type_parts = [t.strip().strip('()') for t in type_str.split(',')]
    values = []
    for item, tpart in zip(items, type_parts):
        values.append(gen_path_scalar(item.strip(), tpart))
    return ','.join(values)


def gen_path_scalar(name: str, ptype: str) -> str:
    """Generate a scalar Path argument value (with quotes for String types)."""
    if ptype in ('String',):
        return '"test-id"'
    if ptype in ('str', '&str'):
        return '"test-id"'
    if ptype in ('i64',):
        return '1i64'
    if ptype in ('i32',):
        return '1i32'
    if ptype in ('u64', 'u32', 'usize'):
        return '1'
    return '"test-id"'


def generate_test_module(crate_name: str, handlers: List[Tuple[str, str, List[str]]],
                         routes: Dict[str, Tuple[str, str]],
                         exported: set,
                         warnings: List[str],
                         has_tower: bool = True,
                         entry_kind: str = DEFAULT_ENTRY_KIND) -> str:
    """Generate the full tests_generated.rs content for a crate."""
    has_direct = any(h in exported for h, _, _ in handlers)
    # Router-based tests require tower; skip them if not available
    can_router = has_tower

    skipped = 0
    tests = []
    for handler_name, sig_line, params in handlers:
        test_code, is_skipped = generate_test_fn(
            handler_name, routes, exported, params, warnings, can_router, entry_kind)
        if is_skipped:
            skipped += 1
        tests.append(test_code)
    joined = '\n'.join(tests)

    lines = []
    # SPDX 头与 allow 由生成器自己产出：以前靠仓库级补丁给 91 个产物加这两样，
    # 每次重生成都会被抹掉（O14 漂移的噪声部分就来自这里）。
    lines.append('// Copyright (C) 2026 annsshadow')
    lines.append('// SPDX-License-Identifier: AGPL-3.0-or-later')
    lines.append('')
    lines.append('#[cfg(test)]')
    lines.append('mod tests {')
    lines.append('    #![allow(non_snake_case)]')

    # 只导入实际用到的符号（按生成后的代码判断，而不是按 handlers 推断）：
    # 旧版按 has_router_test 推断，遇到「在路由表但要求 Session 被跳过」的 crate
    # 会留下 unused import，--all-targets 下直接编译失败。
    if 'Request::builder()' in joined:
        lines.append('    use axum::body::Body;')
        lines.append('    use axum::http::{Request, StatusCode};')
        lines.append('')
        lines.append('    use tower::util::ServiceExt;')
        if 'crate::ws_route(dead_pool())' in joined:
            lines.append('')
            lines.append('    fn dead_pool() -> deadpool_postgres::Pool {')
            lines.append('        use deadpool_postgres::tokio_postgres::{Config, NoTls};')
            lines.append('        deadpool_postgres::Pool::builder(deadpool_postgres::Manager::new(Config::new(), NoTls))')
            lines.append('            .max_size(1)')
            lines.append('            .build()')
            lines.append('            .unwrap()')
            lines.append('    }')
    lines.append('')

    lines.append(joined)
    lines.append('}')
    return '\n'.join(lines)


def has_tower_dep(crate_dir: str) -> bool:
    """Check if the crate has tower as a dependency (needed for router-based tests)."""
    cargo_toml = os.path.join(crate_dir, 'Cargo.toml')
    if not os.path.exists(cargo_toml):
        return False
    try:
        with open(cargo_toml, 'r', encoding='utf-8') as f:
            content = f.read()
        return 'tower' in content
    except Exception:
        return False


def process_crate(crate_name: str, out_dir: Optional[str] = None) -> Tuple[int, int, int, List[str]]:
    """Process a single crate. Returns (total_handlers, generated_count, skipped_count, warnings).

    out_dir 非空时不改工作树：产物写到 <out_dir>/<crate>/tests_generated.rs，
    供漂移门禁逐字比对；lib.rs 的模块声明也不动。
    """
    crate_dir = os.path.join(CRATES_DIR, crate_name)
    if not os.path.isdir(crate_dir):
        return (0, 0, 0, [f'  SKIP {crate_name}: directory not found'])

    rs_files = find_all_rs_files(crate_dir)
    if not rs_files:
        return (0, 0, 0, [])

    handlers = extract_handlers(rs_files)
    if not handlers:
        return (0, 0, 0, [])

    routes = extract_routes(crate_dir)
    # 同名 handler 可能同时定义在 lib.rs 与某个子模块（如 oauth_list 在
    # lib.rs 和 new_handlers.rs 各有一份）。测试函数按 handler 名命名，
    # 必须去重；优先保留在路由表里的那一份（否则会丢掉路由注册测试）。
    handlers.sort(key=lambda h: 0 if h[0] in routes else 1)
    seen = set()
    deduped = []
    for h in handlers:
        if h[0] in seen:
            continue
        seen.add(h[0])
        deduped.append(h)
    handlers = deduped

    exported = get_exported_handlers(crate_dir)
    has_tower = has_tower_dep(crate_dir)
    entry_kind = ROUTER_ENTRY_KINDS.get(crate_name, DEFAULT_ENTRY_KIND)
    warnings = []
    test_module = generate_test_module(
        crate_name, handlers, routes, exported, warnings, has_tower, entry_kind)

    if out_dir:
        output_path = os.path.join(out_dir, crate_name, 'tests_generated.rs')
        os.makedirs(os.path.dirname(output_path), exist_ok=True)
    else:
        output_path = os.path.join(crate_dir, 'src', 'tests_generated.rs')
    # newline='\n'：固定行尾，产物不随平台（Windows CRLF）漂移，门禁可逐字比对。
    with open(output_path, 'w', encoding='utf-8', newline='\n') as f:
        f.write(test_module)
    # 生成器自己过 rustfmt：否则 `cargo fmt --check`（要求换行）与本生成器
    # 的产物（长行）互相打架，两个门禁不可能同时绿。
    run_rustfmt(output_path)

    if out_dir:
        generated = len([h for h, _, params in handlers if get_pool_type(params) != 'session'])
        return (len(handlers), generated, len(handlers) - generated, warnings)

    # Add module declaration to lib.rs if needed
    lib_rs = os.path.join(crate_dir, 'src', 'lib.rs')
    needs_module_decl = True
    if os.path.exists(lib_rs):
        with open(lib_rs, 'r', encoding='utf-8') as f:
            lib_content = f.read()
        if 'mod tests_generated;' in lib_content:
            needs_module_decl = False

    if needs_module_decl and os.path.exists(lib_rs):
        with open(lib_rs, 'r', encoding='utf-8') as f:
            lib_content = f.read()
        insert_pos = lib_content.rfind('mod tests;')
        if insert_pos != -1:
            end_of_line = lib_content.find('\n', insert_pos)
            if end_of_line == -1:
                end_of_line = len(lib_content)
            new_lib_content = (lib_content[:end_of_line] + '\n#[cfg(test)]\nmod tests_generated;\n' +
                             lib_content[end_of_line:])
        else:
            new_lib_content = lib_content.rstrip() + '\n\n#[cfg(test)]\nmod tests_generated;\n'
        # 固定文件尾：不多留空行，否则 `cargo fmt --check` 红。
        new_lib_content = new_lib_content.rstrip() + '\n'
        with open(lib_rs, 'w', encoding='utf-8', newline='\n') as f:
            f.write(new_lib_content)
    
    skipped = sum(1 for _, _, params in handlers if get_pool_type(params) == 'session' or 
                  handlers and routes.get(handlers[0][0]) is None)
    # Actually count skipped properly
    skipped = 0
    for handler_name, _, params in handlers:
        if get_pool_type(params) == 'session':
            skipped += 1
        elif handler_name not in routes:
            skipped += 1
    
    generated = len(handlers) - skipped
    return (len(handlers), generated, skipped, warnings)


def main():
    parser = argparse.ArgumentParser(description='Generate unit tests for oa4rust handlers')
    parser.add_argument('--crate', help='Process a single crate')
    parser.add_argument('--dry-run', action='store_true', help='Print handlers without writing files')
    parser.add_argument('--verbose', action='store_true', help='Show detailed output')
    parser.add_argument('--out-dir', help='写到该目录而不改工作树（门禁逐字比对用）')
    args = parser.parse_args()
    if args.out_dir:
        args.out_dir = os.path.abspath(args.out_dir)
    
    if not os.path.isdir(CRATES_DIR):
        print(f'ERROR: crates directory not found at {CRATES_DIR}', file=sys.stderr)
        sys.exit(1)
    
    crate_names = sorted([
        d for d in os.listdir(CRATES_DIR)
        if os.path.isdir(os.path.join(CRATES_DIR, d)) and d not in EXCLUDE_CRATES
    ])
    
    if args.crate:
        crate_names = [args.crate] if args.crate in crate_names else []
        if not crate_names:
            print(f'ERROR: crate "{args.crate}" not found', file=sys.stderr)
            sys.exit(1)
    
    total_handlers = 0
    total_generated = 0
    total_skipped = 0
    all_warnings = []
    
    for crate_name in crate_names:
        handlers_count, generated_count, skipped_count, warnings = process_crate(crate_name, args.out_dir)
        total_handlers += handlers_count
        total_generated += generated_count
        total_skipped += skipped_count
        all_warnings.extend(warnings)
        
        if handlers_count > 0:
            status = f'{generated_count} covered, {skipped_count} skipped'
            if skipped_count > 0:
                status += f' out of {handlers_count} handlers'
            print(f'  {crate_name}: {status}')
        elif args.verbose:
            print(f'  {crate_name}: no handlers found')
    
    if all_warnings:
        print(f'\nWarnings ({len(all_warnings)}):')
        for w in all_warnings:
            print(w)
    
    print(f'\nTotal: {total_generated} covered, {total_skipped} skipped out of {total_handlers} handlers')

    if ROUTE_UNRESOLVED:
        print(f'ERROR: {len(ROUTE_UNRESOLVED)} 条路由首参无法静态解析（O16 口径）：', file=sys.stderr)
        for rs_file, expr in ROUTE_UNRESOLVED[:20]:
            print(f'  {rs_file}: {expr}', file=sys.stderr)
        raise SystemExit(2)


if __name__ == '__main__':
    main()
