#!/usr/bin/env python3
# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
# -*- coding: utf-8 -*-
"""
gen_openapi_paths.py — 从 oa4rust crates 源码扫描路由，生成完整的 OpenAPI lib.rs。

输出：
  - 直接重写 crates/openapi/src/lib.rs（原子写入）

用法：
  python scripts/gen_openapi_paths.py
"""

import re
import shutil
import subprocess
import sys
import tempfile
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CRATES_DIR = ROOT / "crates"


def run_rustfmt(paths):
    """生成物直接过 rustfmt（与 `cargo fmt --all -- --check` 同一工具链）。

    O13：生成器产出的长行若不过 rustfmt，会和 CI 的格式化门禁互相打架——
    `cargo fmt --check` 要求换行，regen diff 门禁要求逐字相等，两者不可能同时绿。
    """
    exe = shutil.which("rustfmt")
    if not exe:
        print("WARN: rustfmt 不在 PATH，跳过生成物格式化（提交前请手动跑 cargo fmt）")
        return
    for path in paths:
        subprocess.run(
            [exe, "--edition", "2024", str(path)],
            check=True,
            capture_output=True,
        )


OUTPUT_FILE = CRATES_DIR / "openapi" / "src" / "lib.rs"

TAG_MAP = {
    "auth": "authentication",
    "personal": "personal",
    "personal_extend": "personal",
    "control": "control",
    "program_init": "program",
    "attendance": "attendance",
    "attendance_assemble_control": "attendance",
    "attendance_core_entity": "attendance",
    "calendar": "calendar",
    "calendar_assemble_control": "calendar",
    "calendar_core_entity": "calendar",
    "file": "file",
    "file_assemble_control": "file",
    "file_core_entity": "file",
    "general": "general",
    "general_assemble_control": "general",
    "general_core_entity": "general",
    "component": "component",
    "component_assemble_control": "component",
    "component_core_entity": "component",
    "ai": "ai",
    "ai_assemble_control": "ai",
    "ai_core_entity": "ai",
    "message": "message",
    "message_assemble_communicate": "message",
    "message_core_entity": "message",
    "portal": "portal",
    "portal_assemble_designer": "portal",
    "portal_assemble_surface": "portal",
    "portal_core_entity": "portal",
    "process_designer": "process",
    "process_express": "process",
    "process_surface": "process",
    "process_bam": "process",
    "processplatform_assemble_bam": "process",
    "processplatform_assemble_designer": "process",
    "processplatform_assemble_surface": "process",
    "processplatform_core_entity": "process",
    "processplatform_core_express": "process",
    "processplatform_service_processing": "process",
    "program_center": "program",
    "program_center_core_entity": "program",
    "base": "base",
    "query_service": "query",
    "query_express": "query",
    "query_core_entity": "query",
    "query_core_express": "query",
    "query_assemble_designer": "query",
    "query_assemble_surface": "query",
    "query_service_processing": "query",
    "cms_control": "cms",
    "cms_express": "cms",
    "cms_assemble_control": "cms",
    "cms_core_entity": "cms",
    "cms_core_express": "cms",
    "meeting": "meeting",
    "meeting_assemble_control": "meeting",
    "meeting_core_entity": "meeting",
    "jpush": "jpush",
    "jpush_assemble_control": "jpush",
    "jpush_core_entity": "jpush",
    "hotpic": "hotpic",
    "hotpic_assemble_control": "hotpic",
    "hotpic_core_entity": "hotpic",
    "mind": "mind",
    "mind_assemble_control": "mind",
    "mind_core_entity": "mind",
    "correlation": "correlation",
    "correlation_core_entity": "correlation",
    "correlation_core_express": "correlation",
    "correlation_service_processing": "correlation",
    "organization_assemble_control": "organization",
    "organization_assemble_express": "organization",
    "organization_core_entity": "organization",
    "organization_core_express": "organization",
    "console": "console",
    "express": "express",
    "orm": "orm",
    "shared": "shared",
    "openapi": "openapi",
    "mcp_server": "mcp",
}

REQUEST_STRUCTS: dict = {}
USED_REQUEST_TYPES: set = set()


def scan_request_structs():
    """收集请求体 DTO 类型名 -> (crate 名, 模块路径)。

    模块路径是类型从 crate 根可见的路径（如 control::group）。只收 src 下
    非测试文件中的 `pub struct`（测试件不进库目标，re-export 会失败）。
    """
    # 遍历顺序必须确定：同名 DTO（如 GroupCreateRequest 同时存在于 control 与
    # organization_core_entity）靠 setdefault 取先到者，而 iterdir()/rglob() 的
    # 顺序由文件系统决定 —— ext4 与 NTFS 给出不同顺序 ⇒ 生成物随机器漂移，
    # check_openapi_up_to_date.py 在 CI 上误报「生成物落后于路由源码」。
    # 按路径排序后先到者固定为字典序最小者（与已提交产物一致）。
    duplicates = {}
    for crate_dir in sorted(CRATES_DIR.iterdir()):
        if not crate_dir.is_dir():
            continue
        src_dir = crate_dir / "src"
        if not src_dir.is_dir():
            continue
        for rs_file in sorted(src_dir.rglob("*.rs")):
            rel_parts = rs_file.relative_to(src_dir).parts
            if "tests" in rel_parts or any("test" in part.lower() for part in rel_parts):
                continue
            try:
                text = rs_file.read_text(encoding="utf-8")
            except Exception:
                continue
            text = strip_test_modules(text)
            for match in re.finditer(r'pub\s+struct\s+(\w+(?:Create|Update)Request)', text):
                if rs_file.name == "lib.rs":
                    mod_path = ""
                else:
                    mod_path = "::".join(str(part) for part in rs_file.relative_to(src_dir).with_suffix("").parts)
                name = match.group(1)
                origin = (crate_dir.name, mod_path)
                if name in REQUEST_STRUCTS and REQUEST_STRUCTS[name] != origin:
                    duplicates.setdefault(name, [REQUEST_STRUCTS[name]]).append(origin)
                REQUEST_STRUCTS.setdefault(match.group(1), (crate_dir.name, mod_path))
    # 同名 DTO 只会有第一条进 re-export 模块，其余不可达：点名提示，别让
    # 「哪个 crate 的请求体类型被 re-export」变成隐式随机结果。
    for name, origins in sorted(duplicates.items()):
        kept = REQUEST_STRUCTS[name]
        dropped = [o for o in origins if o != kept]
        print(
            "WARN: 请求体 DTO 重名 %s，re-export 取 %s::%s，忽略 %s"
            % (
                name,
                kept[0],
                kept[1] or "(crate root)",
                ", ".join("%s::%s" % (c, m or "(crate root)") for c, m in dropped),
            ),
            file=sys.stderr,
        )


def infer_request_body(path: str, method: str) -> str:
    if method not in ("POST", "PUT", "PATCH"):
        return ""
    p = path.strip("/")
    parts = p.split("/")
    # Skip leading crate-like segment
    if parts:
        first = parts[0]
        if '_' in first:
            parts = parts[1:]
    if len(parts) >= 1:
        entity = parts[0]
        suffix = "Create" if method == "POST" else "Update"
        candidate = f"{entity.capitalize()}{suffix}Request"
        if candidate in REQUEST_STRUCTS:
            return candidate
    return ""


def strip_test_modules(text: str) -> str:
    """移除内联 `#[cfg(test)] mod tests { ... }` 块。

    生成器此前只按**文件路径**排除测试（`tests/`、`*test*.rs`），而
    `body_limit.rs` 这类把测试模块写在业务文件末尾的写法会漏网：
    `#[cfg(test)] mod tests` 里的 `.route("__test_upload", ...)` 被当成
    真实路由写进 OpenAPI（R24 踩过一次）。测试模块不进库目标，扫描前先剥掉。
    按花括号配平删除，处理嵌套大括号。
    """
    out = []
    pos = 0
    pattern = re.compile(r'#\[cfg\(test\)\]\s*(?:pub\s+)?mod\s+\w+\s*\{')
    while True:
        m = pattern.search(text, pos)
        if not m:
            out.append(text[pos:])
            break
        out.append(text[pos:m.start()])
        i = m.end() - 1  # 指向模块的 `{`
        depth = 0
        while i < len(text):
            ch = text[i]
            if ch == '{':
                depth += 1
            elif ch == '}':
                depth -= 1
                if depth == 0:
                    break
            i += 1
        pos = i + 1
    return ''.join(out)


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
    """把字符串/字符字面量内容替换为同长空格，用于定位真正的 .route 站点。"""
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
        if c == "'":
            if i + 2 < n and (s[i + 1] == "\\" or s[i + 2] == "'"):
                j = i + 1
                if s[j] == "\\":
                    j += 2
                else:
                    j += 1
                if j < n and s[j] == "'":
                    for k in range(i, j + 1):
                        out[k] = " "
                    i = j + 1
                    continue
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
    """把 .route 首参表达式解析成真实 URI：字面量 / &fmt / format!；解不出返回 None。"""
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


def parse_routes_from_file(filepath: Path) -> tuple:
    """从 Rust 源码提取 (routes, unresolved)。R216：首参按表达式解析，动态路由不再静默丢弃。"""
    try:
        text = filepath.read_text(encoding="utf-8")
    except Exception:
        return [], []

    text = strip_test_modules(text)
    text_flat = re.sub(r'\s+', ' ', strip_rust_comments(text))
    masked = _mask_strings(text_flat)
    routes = []
    unresolved = []
    seen_keys = set()

    method_call = re.compile(r'(?:crate::)?\b(get|post|put|delete|patch|head|options)\s*\(\s*(?:crate::)?([\w:]+)')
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
            unresolved.append((filepath, path_expr.strip()))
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

        seen_methods = set()
        for mm in method_call.finditer(text_flat[end + 1:j]):
            method_str = mm.group(1).upper()
            handler = mm.group(2).split('::')[-1]
            if method_str in seen_methods:
                continue
            seen_methods.add(method_str)
            key = (path, method_str, handler)
            if key not in seen_keys:
                seen_keys.add(key)
                routes.append((path, method_str, handler))

    return routes, unresolved


def extract_crate_name(filepath: Path) -> str:
    parts = filepath.parts
    for i, part in enumerate(parts):
        if part == "crates" and i + 1 < len(parts):
            return parts[i + 1]
    return "unknown"


def path_to_func_name(crate: str, path: str, method: str, handler: str) -> str:
    """将路由路径转换为唯一函数名。"""
    import hashlib
    p = path.strip("/")
    parts = p.split("/")
    func_parts = [crate]
    for part in parts:
        param_match = re.match(r"\{(.+?)\}", part)
        if param_match:
            func_parts.append(param_match.group(1).lower())
        else:
            s = re.sub(r'([A-Z])', r'_\1', part).lower().strip("_")
            if s and (not func_parts or func_parts[-1] != s):
                func_parts.append(s)
    func_parts.append(handler)
    func_parts.append(method.lower())
    name = "_".join(func_parts)
    # 清洗非法 Rust 标识符字符（路径段可能带 '-' 等，如 config-open）
    name = re.sub(r'[^A-Za-z0-9_]', '_', name)
    # Truncate long names with hash
    if len(name) > 100:
        short = hashlib.md5(f"{path}_{method}".encode()).hexdigest()[:6]
        name = f"{crate}_{short}_{method.lower()}"
    return name


def build_utoipa_attr(http_method: str, path: str, tag: str,
                      path_params: list, request_body: str) -> list:
    """Build utoipa::path attribute lines (multi-line format)."""
    lines = [f"#[utoipa::path({http_method},"]
    lines.append(f'    path = "{path}",')
    lines.append(f'    tag = "{tag}",')

    if path_params:
        items = []
        for pp in path_params:
            items.append(f'        ("{pp}" = String, Path, description = "{pp} parameter")')
        lines.append("    params(")
        lines.append(",\n".join(items))
        lines.append("    ),")

    if request_body:
        lines.append(f"    request_body = {request_body},")

    lines.append("    responses(")
    lines.append('        (status = 200, description = "Success", body = serde_json::Value),')
    lines.append('        (status = 400, description = "Bad Request"),')
    lines.append('        (status = 401, description = "Unauthorized"),')
    lines.append('        (status = 500, description = "Internal Server Error")')
    lines.append("    ),")
    lines.append(")]")
    return lines


def main():
    scan_request_structs()

    all_routes = []
    unresolved = []
    for crate_dir in sorted(CRATES_DIR.iterdir()):
        if not crate_dir.is_dir():
            continue
        src_dir = crate_dir / "src"
        if not src_dir.is_dir():
            continue
        crate_name = crate_dir.name
        # 同样按路径排序：all_routes 的去重按 (crate, path, method) 取先到者，
        # 遍历顺序不确定会让「哪个 handler 被记录」随文件系统变化。
        for rs_file in sorted(src_dir.rglob("*.rs")):
            routes, bad = parse_routes_from_file(rs_file)
            for filepath, expr in bad:
                unresolved.append((filepath, expr))
            for path, method, handler in routes:
                all_routes.append({
                    "crate": crate_name,
                    "path": path,
                    "method": method,
                    "handler": handler,
                })

    if unresolved:
        print("无法静态解析的 .route() 首参：", file=sys.stderr)
        for filepath, expr in unresolved:
            try:
                rel = filepath.relative_to(ROOT).as_posix()
            except Exception:
                rel = str(filepath)
            print(f"  {rel}: {expr}", file=sys.stderr)
        return 2

    seen = set()
    unique = []
    for r in all_routes:
        key = (r["crate"], r["path"], r["method"])
        if key not in seen:
            seen.add(key)
            unique.append(r)

    tags = set()
    funcs = []
    func_names = []
    used_func_names = {}
    for r in sorted(unique, key=lambda x: (x["crate"], x["method"], x["path"])):
        tag = TAG_MAP.get(r["crate"], r["crate"])
        tags.add(tag)
        func_name = path_to_func_name(r["crate"], r["path"], r["method"], r["handler"])
        # 不同路径段蛇形转换后可能撞名（如 market/flag/uninstall vs market_flag/uninstall）
        if func_name in used_func_names:
            used_func_names[func_name] += 1
            func_name = f"{func_name}_{used_func_names[func_name]}"
        else:
            used_func_names[func_name] = 1
        func_names.append(func_name)
        http_method = r["method"].lower()
        path_params = re.findall(r"\{(.+?)\}", r["path"])
        request_body = infer_request_body(r["path"], r["method"])
        if request_body:
            USED_REQUEST_TYPES.add(request_body)

        attr_lines = build_utoipa_attr(http_method, r["path"], tag, path_params, request_body)
        func_body = f"async fn {func_name}() {{}}"
        funcs.append("\n".join(attr_lines + [func_body]))

    # Build lib.rs
    lines = []
    lines.append("// Copyright (C) 2026 annsshadow")
    lines.append("// SPDX-License-Identifier: AGPL-3.0-or-later")
    lines.append("// AUTO-GENERATED by scripts/gen_openapi_paths.py — DO NOT EDIT")
    lines.append(f"// Total: {len(funcs)} path items, {len(tags)} tags")
    # 第 68 轮：输出保持确定性（不含生成时刻）——带时间戳会让产物永远「不干净」，
    # 漂移守卫（check_openapi_up_to_date.py）的 regen diff 也随之恒非空。
    lines.append("")
    lines.append("#![allow(dead_code)]")
    # 路径段的驼峰（如 tableFlag）转蛇形后仍留大写尾巴，统一放行 snake_case 告警
    lines.append("#![allow(non_snake_case)]")
    lines.append("")
    lines.append("use utoipa::OpenApi;")
    lines.append("mod request_types;")
    lines.append("use crate::request_types::*;")
    # O5：手工维护的测试模块（tests.rs）必须挂进模块树——否则文件在≠测试在跑
    # （test_module_registration_guard 正是查这个）。
    lines.append("#[cfg(test)]")
    lines.append("mod tests;")
    lines.append("")

    # Health check
    lines.append('#[utoipa::path(get, path = "/health", tag = "base",')
    lines.append("    responses(")
    lines.append('        (status = 200, description = "Health check"),')
    lines.append("    ),")
    lines.append(")]")
    lines.append("async fn health_check() {}")
    lines.append("")

    # All path handlers
    for f in funcs:
        lines.append(f)
    lines.append("")

    # OpenAPI derive
    lines.append("#[derive(OpenApi)]")
    lines.append("#[openapi(")
    lines.append("    paths(")
    lines.append("        health_check,")
    for name in func_names:
        lines.append(f"        {name},")
    lines.append("    ),")
    lines.append("    tags(")
    for tag in sorted(tags):
        lines.append(f'        (name = "{tag}", description = "{tag.capitalize()} operations"),')
    lines.append("    ),")
    lines.append("    modifiers(&SecurityAddon),")
    lines.append("    info(")
    lines.append('        title = "OA4Rust API",')
    lines.append('        description = "OA4Rust OpenAPI specification (auto-generated)",')
    lines.append('        version = "0.1.0"')
    lines.append("    )")
    lines.append(")]")
    lines.append("pub struct ApiDoc;")
    lines.append("")
    lines.append("/// Security scheme definitions (Bearer token auth, see shared/src/middleware/token.rs).")
    lines.append("pub struct SecurityAddon;")
    lines.append("")
    lines.append("impl utoipa::Modify for SecurityAddon {")
    lines.append("    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {")
    lines.append("        let components = openapi.components.get_or_insert_with(Default::default);")
    lines.append("        components.add_security_scheme(")
    lines.append('            "bearer_token",')
    lines.append("            utoipa::openapi::security::SecurityScheme::Http(")
    lines.append("                utoipa::openapi::security::HttpBuilder::new()")
    lines.append("                    .scheme(utoipa::openapi::security::HttpAuthScheme::Bearer)")
    lines.append('                    .bearer_format("token")')
    lines.append("                    .build(),")
    lines.append("            ),")
    lines.append("        );")
    lines.append("    }")
    lines.append("}")

    content = "\n".join(lines)

    # 生成请求体 DTO 的 re-export 模块：utoipa 6 的宏要求 request_body 类型
    # 在 openapi crate 作用域内可解析（utoipa 4 只记路径不解析），
    # 用完全限定 re-export 让宏能拿到类型定义。
    rt_lines = [
        "// Copyright (C) 2026 annsshadow",
        "// SPDX-License-Identifier: AGPL-3.0-or-later",
        "// AUTO-GENERATED by scripts/gen_openapi_paths.py — DO NOT EDIT",
        "// Re-exports 请求体 DTO 类型，供 utoipa 宏在 openapi crate 作用域内解析。",
        "",
    ]
    for type_name in sorted(USED_REQUEST_TYPES):
        crate_name, mod_path = REQUEST_STRUCTS[type_name]
        if mod_path:
            rt_lines.append(f"pub use {crate_name}::{mod_path}::{type_name};")
        else:
            rt_lines.append(f"pub use {crate_name}::{type_name};")
    rt_content = "\n".join(rt_lines) + "\n"
    rt_path = OUTPUT_FILE.parent / "request_types.rs"
    fd2, tmp2 = tempfile.mkstemp(suffix=".rs", dir=str(rt_path.parent))
    try:
        with os.fdopen(fd2, 'w', encoding='utf-8') as f:
            f.write(rt_content)
        os.replace(tmp2, str(rt_path))
    except Exception:
        if os.path.exists(tmp2):
            os.remove(tmp2)
        raise

    # Atomic write
    output_dir = OUTPUT_FILE.parent
    output_dir.mkdir(parents=True, exist_ok=True)
    fd, tmp_path = tempfile.mkstemp(suffix=".rs", dir=str(output_dir))
    try:
        with os.fdopen(fd, 'w', encoding='utf-8') as f:
            f.write(content)
        os.replace(tmp_path, str(OUTPUT_FILE))
    except Exception:
        if os.path.exists(tmp_path):
            os.remove(tmp_path)
        raise

    print(f"Generated {len(funcs)} path items, {len(tags)} tags -> {OUTPUT_FILE}")
    # 只格式化本脚本自己产出的文件（request_types.rs 与 lib.rs）。tests.rs 是
    # 手工维护的测试模块，由 `cargo fmt` 负责；若在这里顺手格式化它，
    # check_openapi_up_to_date.py 的 finally 只回滚 TARGETS，就会把工作树弄脏。
    run_rustfmt([rt_path, OUTPUT_FILE])


if __name__ == "__main__":
    main()
