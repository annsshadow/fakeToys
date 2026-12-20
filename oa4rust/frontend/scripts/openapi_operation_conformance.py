#!/usr/bin/env python3
# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""OpenAPI operation 级 conformance（P1-6 最小可跑轨）。

对**运行中的后端**逐 operation 发真实请求，用 OpenAPI 文档声明的响应做校验：
状态码必须在 documented responses 里；文档声明了 application/json 时响应必须是
合法 JSON 且通过该 operation 的 JSON Schema（$ref 解析后）。

为什么只做 GET：GET 无副作用，可以安全打真库；POST/PUT/DELETE 需要请求体与
业务前置条件，不在最小轨范围。

口径（报告里逐项写清）：
- eligible：OpenAPI 里 method=GET、路径无 `{param}`、无 required query/header 参数、
  未标 deprecated 的 operation；
- attempted：实际发出的请求（受 --max-ops 限制）；
- skipped：eligible 之外的全部 GET（逐条给原因计数）；
- pass / violation / baselined：校验结果，baselined 是已登记在 --baseline 里的已知失败。

默认**只报告不阻塞**（exit 0）；`--fail-on-new` 时，出现未登记违规才 exit 1。
CI 里挂在 e2e-live（dispatch 专轨），报告作为 artifact 上传。

依赖：只用 Python 标准库（urllib / http.server / json）。不联网下载任何包。
"""

import argparse
import json
import re
import shutil
import sys
import tempfile
import threading
import urllib.error
import urllib.request
from collections import Counter
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

HTTP_METHODS = ("get", "post", "put", "delete", "patch", "head", "options")

# t449：op 级一致性只覆盖「与会话/写入相关」的四族。族名按路径里的模块段匹配，
# 不按任务里的口述名字猜。
WRITE_FAMILIES = ("read", "task", "taskcompleted", "review")
WRITE_PATH_HINT = "/v2/list/create/"


# ─────────────────────────── OpenAPI 读取 ───────────────────────────


def load_openapi(src: str) -> dict:
    """从 URL 或本地文件读 OpenAPI JSON。"""
    if src.startswith("http://") or src.startswith("https://"):
        with urllib.request.urlopen(src, timeout=60) as resp:
            return json.load(resp)
    return json.loads(Path(src).read_text(encoding="utf-8"))


def resolve_ref(doc: dict, schema, depth: int = 0):
    """把 `$ref` 解析成目标 schema（保留同级兄弟键，兼容 OpenAPI 3.1）。"""
    if not isinstance(schema, dict) or depth > 32:
        return schema
    ref = schema.get("$ref")
    if not ref:
        return schema
    node = doc
    for part in ref.lstrip("#/").split("/"):
        part = part.replace("~1", "/").replace("~0", "~")
        node = node[part]
    merged = dict(node)
    for k, v in schema.items():
        if k != "$ref":
            merged[k] = v
    return resolve_ref(doc, merged, depth + 1)


def response_schema(doc: dict, op: dict, status: int):
    """该 operation 对 status 声明的 JSON schema（没有 content 时返回 ("none")）。"""
    responses = op.get("responses", {})
    key = str(status)
    if key not in responses:
        # OpenAPI 允许范围键 2XX / 默认
        range_key = f"{status // 100}XX"
        if range_key in responses:
            key = range_key
        elif "default" in responses:
            key = "default"
        else:
            return None, "undocumented"
    resp = responses[key]
    if not isinstance(resp, dict):
        return None, "no_content"
    content = resp.get("content") or {}
    if not content:
        return None, "no_content"
    media = content.get("application/json") or content.get("*/*")
    if media is None:
        # 声明了 content 但都不是 JSON：只要正文为空即可。
        return None, "non_json_content"
    return resolve_ref(doc, media.get("schema") or {}), "json"


# ─────────────────────────── 最小 JSON Schema 校验器 ───────────────────────────


def _type_ok(instance, ty: str) -> bool:
    if ty == "object":
        return isinstance(instance, dict)
    if ty == "array":
        return isinstance(instance, list)
    if ty == "string":
        return isinstance(instance, str)
    if ty == "boolean":
        return isinstance(instance, bool)
    if ty == "null":
        return instance is None
    if ty == "integer":
        return isinstance(instance, int) and not isinstance(instance, bool)
    if ty == "number":
        return isinstance(instance, (int, float)) and not isinstance(instance, bool)
    return True  # 未知 type：不判


def validate(instance, schema: dict, path: str = "$", errors: list | None = None) -> list:
    """返回错误列表。支持 type/required/properties/items/enum/nullable/allOf/anyOf/oneOf。"""
    if errors is None:
        errors = []
    if not isinstance(schema, dict):
        return errors
    if "nullable" in schema and schema["nullable"] and instance is None:
        return errors
    if "enum" in schema and instance not in schema["enum"]:
        errors.append(f"{path}: 值 {instance!r} 不在 enum {schema['enum']!r} 中")
    ty = schema.get("type")
    types = ty if isinstance(ty, list) else ([ty] if ty else [])
    if types and not any(_type_ok(instance, t) for t in types):
        errors.append(f"{path}: 类型不符，期望 {types} 实际 {type(instance).__name__}")
        return errors
    if "required" in schema and isinstance(instance, dict):
        for key in schema["required"]:
            if key not in instance:
                errors.append(f"{path}: 缺少 required 字段 {key!r}")
    props = schema.get("properties") or {}
    if isinstance(instance, dict):
        for key, sub in props.items():
            if key in instance:
                validate(instance[key], sub, f"{path}.{key}", errors)
    if isinstance(instance, list) and "items" in schema:
        for i, item in enumerate(instance):
            validate(item, schema["items"], f"{path}[{i}]", errors)
    for sub in schema.get("allOf") or []:
        validate(instance, sub, path, errors)
    if "anyOf" in schema:
        if not any(not validate(instance, sub, path, []) for sub in schema["anyOf"]):
            errors.append(f"{path}: 不满足 anyOf 任一分支")
    if "oneOf" in schema:
        hits = sum(1 for sub in schema["oneOf"] if not validate(instance, sub, path, []))
        if hits != 1:
            errors.append(f"{path}: oneOf 命中 {hits} 个分支（需恰好 1 个）")
    return errors


# ─────────────────────────── operation 枚举与请求 ───────────────────────────


def classify_operations(doc: dict) -> tuple[list, Counter]:
    """返回 (eligible operations, 跳过原因计数)。"""
    eligible = []
    skipped = Counter()
    for path, item in (doc.get("paths") or {}).items():
        if not isinstance(item, dict):
            continue
        for method, op in item.items():
            if method.lower() not in HTTP_METHODS or not isinstance(op, dict):
                continue
            if method.lower() != "get":
                skipped["non_get"] += 1
                continue
            if op.get("deprecated"):
                skipped["deprecated"] += 1
                continue
            if "{" in path:
                skipped["path_param"] += 1
                continue
            params = list(item.get("parameters") or []) + list(op.get("parameters") or [])
            required = [
                p
                for p in params
                if isinstance(p, dict) and p.get("required") and p.get("in") in ("query", "header", "cookie")
            ]
            if required:
                skipped["required_param"] += 1
                continue
            eligible.append((path, op))
    return eligible, skipped


def http_get(url: str, timeout: float):
    """返回 (status, content_type, body bytes)；连接失败返回 (None, "", b"")。"""
    req = urllib.request.Request(url, method="GET", headers={"Accept": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return resp.status, resp.headers.get("Content-Type", ""), resp.read()
    except urllib.error.HTTPError as exc:
        return exc.code, exc.headers.get("Content-Type", ""), exc.read()
    except (urllib.error.URLError, TimeoutError, ConnectionError) as exc:
        return None, str(exc), b""


def check_operation(doc, base_url, path, op, timeout) -> dict:
    url = base_url.rstrip("/") + path
    status, ctype, body = http_get(url, timeout)
    rec = {"path": path, "url": url, "violations": []}
    if status is None:
        rec["violations"].append({"kind": "request_failed", "detail": ctype})
        return rec
    rec["status"] = status
    schema, kind = response_schema(doc, op, status)
    if kind == "undocumented":
        rec["violations"].append(
            {"kind": "undocumented_status", "detail": f"{status} 不在 documented responses 里"}
        )
        return rec
    text = body.decode("utf-8", "replace").strip()
    if kind == "no_content" or kind == "non_json_content":
        # 错误状态（4xx/5xx）只校验「状态码已声明」：本仓生成的 OpenAPI 不给错误
        # 信封写 content，若对每个 401 都报「有正文」，报告会被同一类噪声淹没。
        # 成功状态（2xx/3xx）则严格要求：声明了 content 才允许有正文。
        if text and status < 400:
            rec["violations"].append(
                {"kind": "unexpected_body", "detail": f"status {status} 未声明 JSON content，却返回了正文"}
            )
        return rec
    if not text:
        if schema:
            rec["violations"].append(
                {"kind": "empty_body", "detail": f"status {status} 声明了 JSON schema，但正文为空"}
            )
        return rec
    try:
        payload = json.loads(text)
    except json.JSONDecodeError as exc:
        rec["violations"].append({"kind": "invalid_json", "detail": str(exc)})
        return rec
    for err in validate(payload, schema):
        rec["violations"].append({"kind": "schema", "detail": err})
    return rec


def operation_key(rec: dict) -> str:
    return f"GET {rec['path']}"


# ─────────────────── t925：必填参数缺失 → 4xx 而非 5xx ───────────────────
#
# classify_operations 把带 required 参数的 operation 全部以 required_param 跳过
# （见 :190-192），那一轨永远不会发现「必填参数缺失时服务端 panic/500」这类缺陷。
# 本检查补这一格，覆盖两个位点：required query 参数（不带 query 发请求）与
# required requestBody 字段（发空 {} body）。唯一违规 = 5xx（服务端崩溃）；
# 2xx 归 info（查询/判断类接口缺参返回默认值的既有设计，非违规）。


def _required_body_fields(doc: dict, op: dict) -> list:
    """展开 requestBody 的 schema（支持 $ref），返回必填字段名列表。"""
    rb = op.get("requestBody")
    if not isinstance(rb, dict) or not rb.get("required"):
        return []
    sch = (rb.get("content", {}).get("application/json", {}) or {}).get("schema", {})
    if not isinstance(sch, dict):
        return []
    ref = sch.get("$ref", "")
    if ref:
        sch = doc.get("components", {}).get("schemas", {}).get(ref.split("/")[-1], {})
    req = sch.get("required", []) if isinstance(sch, dict) else []
    return [str(x) for x in req]


def classify_required_param_operations(doc: dict) -> tuple[list, Counter]:
    """枚举带「必填参数」且路径无 {param} 的 operation，覆盖两个位点：

    1) query：required query 参数（GET 等）→ 不带 query 发请求；
    2) body：required requestBody 字段（POST/PUT）→ 发空 {} body。

    返回 ([(path, method, op, required_names, place)], 跳过原因计数)。
    判据统一为「必填参数缺失时必须 4xx，绝不能 5xx」（5xx = 服务端崩溃）。
    header/cookie 参数多为认证凭据，缺失天然 401，计入跳过。
    """
    picked = []
    skipped = Counter()
    for path, item in (doc.get("paths") or {}).items():
        if not isinstance(item, dict):
            continue
        for method, op in item.items():
            if method.lower() not in HTTP_METHODS or not isinstance(op, dict):
                continue
            if op.get("deprecated"):
                skipped["deprecated"] += 1
                continue
            if "{" in path:
                skipped["path_param"] += 1
                continue
            params = list(item.get("parameters") or []) + list(op.get("parameters") or [])
            required_query = [
                str(p.get("name") or "") for p in params
                if isinstance(p, dict) and p.get("required") and p.get("in") == "query"
            ]
            required_body = _required_body_fields(doc, op)
            if required_query:
                picked.append((path, method.lower(), op, required_query, "query"))
            elif required_body:
                picked.append((path, method.lower(), op, required_body, "body"))
            else:
                skipped["no_required_param"] += 1
    return picked, skipped


def check_missing_required(base_url, path, method, required_names, place, timeout) -> dict:
    """必填参数全不传地发请求，断言「不 5xx」。

    唯一违规是 5xx（服务端崩溃）。4xx = 参数校验/认证正确拒绝；2xx = 查询/判断类
    接口缺参返回默认值的既有设计（如 POST /group/has/role 缺 group 返回 false），
    记入 info 观察项而非违规——强制这类接口 4xx 反而违背其契约。
    """
    url = base_url.rstrip("/") + path
    if place == "body":
        status, ctype, body = http_post_method(url, method, None, timeout)
    else:
        status, ctype, body = http_get(url, timeout)
    rec = {"path": path, "method": method, "place": place, "url": url,
           "required": required_names, "violations": [], "info": []}
    if status is None:
        rec["violations"].append({"kind": "request_failed", "detail": ctype})
        return rec
    rec["status"] = status
    if 500 <= status <= 599:
        rec["violations"].append({
            "kind": "missing_required_5xx",
            "detail": f"必填{('query' if place=='query' else 'body')}参数 {required_names} 全缺失时返回 {status}（应 4xx 参数校验失败；5xx 说明服务端崩溃）",
        })
    elif 200 <= status <= 399:
        rec["info"].append({
            "kind": "missing_required_2xx",
            "detail": f"必填{('query' if place=='query' else 'body')}参数 {required_names} 全缺失时返回 {status}（查询/判断类接口缺参返回默认值的既有设计；非违规，仅观察）",
        })
    # 4xx（含 401/403/400/422）：参数校验/认证正确拒绝，pass。
    return rec


# ─────────────────── t449：写 operation 的 op 级一致性 ───────────────────


def classify_write_operations(doc: dict) -> tuple[list, Counter]:
    """四族里 method=POST、路径含 `/v2/list/create/` 的 operation。

    返回 ([(path, op, operationId)], 跳过原因计数)。operationId 用规范原文。
    """
    picked = []
    skipped = Counter()
    for path, item in (doc.get("paths") or {}).items():
        if not isinstance(item, dict):
            continue
        for method, op in item.items():
            if method.lower() not in HTTP_METHODS or not isinstance(op, dict):
                continue
            if method.lower() != "post":
                continue
            if not any(f"/{family}/" in path for family in WRITE_FAMILIES):
                skipped["other_family"] += 1
                continue
            if WRITE_PATH_HINT not in path:
                skipped["not_v2_list_create"] += 1
                continue
            picked.append((path, op, str(op.get("operationId") or "")))
    return picked, skipped


def fill_path(path: str, params: dict) -> str | None:
    """把 `{id}` / `{count}` 之类填成真实值；缺值返回 None（不造 id）。"""
    names = re.findall(r"\{([^}]+)\}", path)
    if any(name not in params for name in names):
        return None
    out = path
    for name in names:
        out = out.replace("{" + name + "}", str(params[name]))
    return out


def http_post(url: str, token: str | None, timeout: float):
    """POST（空 JSON 体）。返回 (status, content_type, body bytes)。"""
    headers = {"Accept": "application/json", "Content-Type": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    req = urllib.request.Request(url, data=b"{}", method="POST", headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return resp.status, resp.headers.get("Content-Type", ""), resp.read()
    except urllib.error.HTTPError as exc:
        return exc.code, exc.headers.get("Content-Type", ""), exc.read()
    except (urllib.error.URLError, TimeoutError, ConnectionError) as exc:
        return None, str(exc), b""


def http_post_method(url: str, method: str, token: str | None, timeout: float):
    """任意写方法（空 JSON 体）。返回 (status, content_type, body bytes)。"""
    headers = {"Accept": "application/json", "Content-Type": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    req = urllib.request.Request(url, data=b"{}", method=method.upper(), headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return resp.status, resp.headers.get("Content-Type", ""), resp.read()
    except urllib.error.HTTPError as exc:
        return exc.code, exc.headers.get("Content-Type", ""), exc.read()
    except (urllib.error.URLError, TimeoutError, ConnectionError) as exc:
        return None, str(exc), b""


def check_write_operation(doc, base_url, path, op, timeout, params,
                          auth_token=None, forbidden_token=None) -> dict:
    """op 级一致性：匿名必须 401；带 token 必领文档化状态并校验 schema；
    给了 forbidden_token 且文档声明 403 时必须 403。"""
    real = fill_path(path, params)
    rec = {"operation_id": op.get("operationId"), "path": path, "violations": []}
    if real is None:
        rec["skipped"] = "path_param_missing"
        return rec
    url = base_url.rstrip("/") + real
    rec["url"] = url

    status, ctype, body = http_post(url, None, timeout)
    if status is None:
        rec["violations"].append({"kind": "request_failed", "detail": ctype})
        return rec
    rec["anonymous_status"] = status
    if status != 401:
        rec["violations"].append({
            "kind": "anonymous_write_not_rejected",
            "detail": f"匿名 POST 期望 401，实际 {status}（写端点必须要求会话）",
        })

    if auth_token:
        status, ctype, body = http_post(url, auth_token, timeout)
        rec["authorized_status"] = status
        schema, kind = response_schema(doc, op, status)
        if kind == "undocumented":
            rec["violations"].append({
                "kind": "undocumented_status",
                "detail": f"{status} 不在 documented responses 里",
            })
        elif kind == "json":
            try:
                payload = json.loads(body.decode("utf-8", "replace") or "null")
            except json.JSONDecodeError as exc:
                rec["violations"].append({"kind": "invalid_json", "detail": str(exc)})
            else:
                for err in validate(payload, schema):
                    rec["violations"].append({"kind": "schema", "detail": err})

    if forbidden_token and "403" in (op.get("responses") or {}):
        status, _, _ = http_post(url, forbidden_token, timeout)
        rec["forbidden_status"] = status
        if status != 403:
            rec["violations"].append({
                "kind": "forbidden_not_enforced",
                "detail": f"无权限 token 期望 403，实际 {status}",
            })
    return rec


# ─────────────────────────── 报告 ───────────────────────────


def write_report(out_dir: Path, doc, base_url: str, records: list, skipped: Counter,
                 eligible_total: int, baselined: set, max_ops: int) -> dict:
    out_dir.mkdir(parents=True, exist_ok=True)
    violations = [r for r in records if r["violations"] and operation_key(r) not in baselined]
    known = [r for r in records if r["violations"] and operation_key(r) in baselined]
    summary = {
        "base_url": base_url,
        "openapi_paths": len((doc.get("paths") or {})),
        "eligible_get_operations": eligible_total,
        "attempted": len(records),
        "truncated_by_max_ops": max_ops if eligible_total > max_ops else 0,
        "skipped_by_reason": dict(sorted(skipped.items())),
        "passed": len([r for r in records if not r["violations"]]),
        "violations_new": len(violations),
        "violations_baselined": len(known),
    }
    report = {"summary": summary, "new_violations": violations, "baselined": known,
              "records": records}
    (out_dir / "report.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    lines = [
        "# OpenAPI operation conformance 报告",
        "",
        f"- 后端：`{base_url}`",
        f"- OpenAPI path items：{summary['openapi_paths']}",
        f"- eligible GET operations：{summary['eligible_get_operations']}",
        f"- 实际请求：{summary['attempted']}（--max-ops 截断：{summary['truncated_by_max_ops'] or '否'}）",
        f"- 通过：{summary['passed']}；新违规：{summary['violations_new']}；基线内：{summary['violations_baselined']}",
        "",
        "## 跳过（原因计数）",
        "",
    ]
    for reason, n in summary["skipped_by_reason"].items():
        lines.append(f"- `{reason}`：{n}")
    lines += ["", "## 新违规", ""]
    if not violations:
        lines.append("（无）")
    for rec in violations:
        for v in rec["violations"]:
            lines.append(f"- `{operation_key(rec)}` → [{v['kind']}] {v['detail']}")
    lines += ["", "## 基线内（已知失败）", ""]
    lines.append(f"{len(known)} 条" if known else "（无）")
    (out_dir / "report.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    return summary


# ─────────────────────────── 自检（含注入反证） ───────────────────────────


def self_test(base_url: str = "http://127.0.0.1") -> int:
    """起本地 fixture 服务，验证「schema 不符 → 报告点名；修好 → 消失」。"""
    doc = {
        "openapi": "3.0.0",
        "paths": {
            "/conformance/ok": {
                "get": {
                    "responses": {
                        "200": {"content": {"application/json": {
                            "schema": {"type": "object", "required": ["a"],
                                       "properties": {"a": {"type": "string"}}}}}}
                    }
                }
            },
            "/conformance/bad": {
                "get": {
                    "responses": {
                        "200": {"content": {"application/json": {
                            "schema": {"type": "object", "required": ["a"],
                                       "properties": {"a": {"type": "string"}}}}}}
                    }
                }
            },
            "/conformance/wrong-type": {
                "get": {
                    "responses": {
                        "200": {"content": {"application/json": {
                            "schema": {"type": "object", "required": ["a"],
                                       "properties": {"a": {"type": "string"}}}}}}
                    }
                }
            },
            "/conformance/undocumented": {
                "get": {"responses": {"200": {"description": "ok"}}}
            },
        },
    }

    state = {"bad_is_fixed": False}

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):  # noqa: N802
            if self.path == "/conformance/ok":
                payload, status = {"a": "x"}, 200
            elif self.path == "/conformance/bad":
                payload = {"a": "x"} if state["bad_is_fixed"] else {"b": 1}
                status = 200
            elif self.path == "/conformance/wrong-type":
                payload, status = {"a": 5}, 200
            else:
                payload, status = {}, 500
            body = json.dumps(payload).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *args):
            pass

    server = HTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    url = f"http://127.0.0.1:{port}"

    def run_once() -> str:
        """跑一轮并把报告落盘，返回 report.md 的正文。"""
        eligible, skipped = classify_operations(doc)
        recs = [check_operation(doc, url, p, op, 5) for p, op in eligible]
        out = Path(tempfile.mkdtemp(prefix="openapi_conformance_selftest_"))
        try:
            write_report(out, doc, url, recs, skipped, len(eligible), set(), 0)
            return (out / "report.md").read_text(encoding="utf-8")
        finally:
            shutil.rmtree(out, ignore_errors=True)

    checks = []
    try:
        bad = run_once()
        checks.append(("注入后：schema 缺 required 字段的 operation 必须出现在报告里",
                       "GET /conformance/bad" in bad))
        checks.append(("注入后：类型不符的 operation 必须出现在报告里",
                       "GET /conformance/wrong-type" in bad))
        checks.append(("注入后：未声明状态码的 operation 必须出现在报告里",
                       "GET /conformance/undocumented" in bad))
        checks.append(("正常 operation 不得误报", "GET /conformance/ok" not in bad))
        state["bad_is_fixed"] = True
        after = run_once()
        checks.append(("还原后：/conformance/bad 从报告里消失",
                       "GET /conformance/bad" not in after))
    finally:
        server.shutdown()

    ok = True
    for label, passed in checks:
        print(("  PASS " if passed else "  FAIL ") + label)
        ok = ok and passed
    return 0 if ok else 1


def self_test_write_ops() -> int:
    """四族写 operation 的 op 级一致性自测（离线，不依赖真后端）。

    假服务对四族 POST 的行为：匿名 401；`bad` token 403；`good` token 200 + 合法 schema。
    注入 state["anonymous_succeeds"]=True 让匿名也 200 → 四条断言必须变红，再还原。
    """
    families = {
        "read": "/processplatform/assemble/surface/read/v2/list/create/{id}/next/{count}",
        "task": "/processplatform/assemble/surface/task/v2/list/create/{id}/next/{count}",
        "taskcompleted": "/processplatform/assemble/surface/taskcompleted/v2/list/create/{id}/next/{count}",
        "review": "/processplatform/assemble/surface/review/v2/list/create/{id}/next/{count}",
    }
    ok_schema = {
        "type": "object",
        "required": ["data", "count"],
        "properties": {
            "data": {"type": "array", "items": {"type": "object"}},
            "count": {"type": "integer"},
        },
    }
    doc = {"openapi": "3.0.0", "paths": {}}
    for family, path in families.items():
        doc["paths"][path] = {
            "post": {
                "operationId": f"{family}_v2_list_create_next",
                "responses": {
                    "200": {"content": {"application/json": {"schema": ok_schema}}},
                    "401": {"description": "unauthorized"},
                    "403": {"description": "forbidden"},
                },
            }
        }

    state = {"anonymous_succeeds": False}

    class Handler(BaseHTTPRequestHandler):
        def do_POST(self):  # noqa: N802
            auth = self.headers.get("Authorization") or ""
            if auth == "Bearer bad":
                status, payload = 403, {}
            elif auth == "Bearer good":
                status, payload = 200, {"data": [{"id": "x"}], "count": 1}
            elif not auth and state["anonymous_succeeds"]:
                # 注入：匿名也写成功，断言必须变红。
                status, payload = 200, {"data": [], "count": 0}
            else:
                status, payload = 401, {}
            body = json.dumps(payload).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *args):
            pass

    server = HTTPServer(("127.0.0.1", 0), Handler)
    url = f"http://127.0.0.1:{server.server_address[1]}"
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()

    def run_once() -> list:
        picked, _ = classify_write_operations(doc)
        return [
            check_write_operation(doc, url, p, op, 5, {"id": "1", "count": "10"},
                                  auth_token="good", forbidden_token="bad")
            for p, op, _ in picked
        ]

    checks = []
    try:
        clean = run_once()
        checks.append(("四族都被枚举出来", len(clean) == 4))
        checks.append((
            "operationId 用规范原文",
            {r["operation_id"] for r in clean} == {f"{f}_v2_list_create_next" for f in families},
        ))
        checks.append((
            "干净实现：四族全部通过（匿名 401 / 授权 200+schema / 无权限 403）",
            all(not r["violations"] for r in clean),
        ))
        if any(r["violations"] for r in clean):
            print("    干净档违规：", [r for r in clean if r["violations"]][:2])

        state["anonymous_succeeds"] = True
        injected = run_once()
        checks.append((
            "注入匿名写成功：四族都必须点名 anonymous_write_not_rejected",
            all(
                any(v["kind"] == "anonymous_write_not_rejected" for v in r["violations"])
                for r in injected
            ),
        ))
        state["anonymous_succeeds"] = False
        restored = run_once()
        checks.append(("还原后：四族重新通过", all(not r["violations"] for r in restored)))
    finally:
        server.shutdown()

    ok = True
    for label, passed in checks:
        print(("  PASS " if passed else "  FAIL ") + label)
        ok = ok and passed
    return 0 if ok else 1


# ─────────────────────────── CLI ───────────────────────────


def self_test_missing_required() -> int:
    """必填参数缺失检查的离线自测：干净档缺参 400（pass），注入缺参 500 必须点名。"""
    doc = {
        "openapi": "3.0.0",
        "paths": {
            "/conformance/needed": {
                "get": {
                    "operationId": "needed_get",
                    "parameters": [
                        {"name": "id", "in": "query", "required": True,
                         "schema": {"type": "string"}},
                    ],
                    "responses": {"200": {"description": "ok"}, "400": {"description": "bad"}},
                }
            },
            "/conformance/open": {
                "get": {
                    "operationId": "open_get",
                    "parameters": [
                        {"name": "q", "in": "query", "required": False,
                         "schema": {"type": "string"}},
                    ],
                    "responses": {"200": {"description": "ok"}},
                }
            },
            "/conformance/body": {
                "post": {
                    "operationId": "body_post",
                    "requestBody": {
                        "required": True,
                        "content": {"application/json": {"schema": {
                            "type": "object", "required": ["name"],
                            "properties": {"name": {"type": "string"}},
                        }}},
                    },
                    "responses": {"200": {"description": "ok"}, "400": {"description": "bad"}},
                }
            },
        },
    }

    state = {"missing_returns_500": False}

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):  # noqa: N802
            if "/conformance/open" in (self.path or ""):
                status = 200  # 查询类接口：缺参返回默认值
            elif "id=" in (self.path or ""):
                status = 200
            else:
                status = 500 if state["missing_returns_500"] else 400
            body = b"{}"
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_POST(self):  # noqa: N802
            length = int(self.headers.get("Content-Length") or 0)
            payload = self.rfile.read(length) if length else b""
            # 带 name 字段 → 200；空 body {} → 缺 name → 400（或注入 500）
            has_name = b'"name"' in payload
            if has_name:
                status = 200
            else:
                status = 500 if state["missing_returns_500"] else 400
            body = b"{}"
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *args):
            pass

    server = HTTPServer(("127.0.0.1", 0), Handler)
    url = f"http://127.0.0.1:{server.server_address[1]}"
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()

    checks = []
    try:
        picked, _ = classify_required_param_operations(doc)
        names = sorted((p, place) for p, _, _, _, place in picked)
        checks.append(("枚举 query + body 两类必填（open 被跳过）",
                       names == [("/conformance/body", "body"),
                                 ("/conformance/needed", "query")]))
        clean = check_missing_required(url, "/conformance/needed", "get", ["id"], "query", 5)
        checks.append(("干净档：缺参返回 400 → 无违规",
                       clean.get("status") == 400 and not clean["violations"]))
        clean_body = check_missing_required(url, "/conformance/body", "post", ["name"], "body", 5)
        checks.append(("body 干净档：缺 name 返回 400 → 无违规",
                       clean_body.get("status") == 400 and not clean_body["violations"]))
        state["missing_returns_500"] = False
        twoxx = check_missing_required(url, "/conformance/open", "get", ["q"], "query", 5)
        checks.append(("2xx 缺参返回：记 info 不记 violation（判断类接口设计）",
                       twoxx.get("status") == 200 and not twoxx["violations"]
                       and any(i["kind"] == "missing_required_2xx" for i in twoxx.get("info", []))))
        state["missing_returns_500"] = True
        injected = check_missing_required(url, "/conformance/needed", "get", ["id"], "query", 5)
        checks.append(("注入缺参 500 → 必须点名 missing_required_5xx",
                       any(v["kind"] == "missing_required_5xx" for v in injected["violations"])))
        injected_body = check_missing_required(url, "/conformance/body", "post", ["name"], "body", 5)
        checks.append(("body 注入缺参 500 → 必须点名 missing_required_5xx",
                       any(v["kind"] == "missing_required_5xx" for v in injected_body["violations"])))
        state["missing_returns_500"] = False
        restored = check_missing_required(url, "/conformance/needed", "get", ["id"], "query", 5)
        checks.append(("还原后：缺参 400 → 无违规", not restored["violations"]))
    finally:
        server.shutdown()

    ok = True
    for label, passed in checks:
        print(("  PASS " if passed else "  FAIL ") + label)
        ok = ok and passed
    return 0 if ok else 1


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--base-url", default="http://127.0.0.1:3000")
    ap.add_argument("--openapi", default="http://127.0.0.1:3000/openapi.json",
                    help="OpenAPI JSON 的 URL 或本地路径")
    ap.add_argument("--out-dir", type=Path, default=Path("openapi-conformance"))
    ap.add_argument("--max-ops", type=int, default=200,
                    help="最多请求多少个 operation（0 = 全部）")
    ap.add_argument("--timeout", type=float, default=10.0)
    ap.add_argument("--baseline", type=Path, default=None,
                    help="已知失败的 operation 列表（JSON：{\"operations\": [\"GET /path\"]}）")
    ap.add_argument("--fail-on-new", action="store_true",
                    help="出现未登记违规时 exit 1（默认只报告）")
    ap.add_argument("--write-families", action="store_true",
                    help="额外跑四族写 operation 的 op 级一致性（需 --auth-token）")
    ap.add_argument("--auth-token", default=None,
                    help="写 operation 一致性用的会话 token（Bearer）")
    ap.add_argument("--forbidden-token", default=None,
                    help="无权限会话 token：规范声明了 403 时断言必须 403")
    ap.add_argument("--path-param", action="append", default=[],
                    metavar="NAME=VALUE",
                    help="填充路径参数（如 --path-param id=1 --path-param count=10）")
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--check-missing-required", action="store_true",
                    help="额外检查：必填 query 参数缺失时 4xx 而非 5xx")
    args = ap.parse_args()

    if args.self_test:
        rc_get = self_test()
        rc_write = self_test_write_ops()
        rc_missing = self_test_missing_required()
        return 0 if rc_get == 0 and rc_write == 0 and rc_missing == 0 else 1

    doc = load_openapi(args.openapi)
    eligible, skipped = classify_operations(doc)
    limit = len(eligible) if args.max_ops == 0 else min(args.max_ops, len(eligible))
    baselined = set()
    if args.baseline and args.baseline.exists():
        baselined = set(json.loads(args.baseline.read_text(encoding="utf-8")).get("operations", []))

    records = []
    for path, op in eligible[:limit]:
        records.append(check_operation(doc, args.base_url, path, op, args.timeout))

    summary = write_report(args.out_dir, doc, args.base_url, records, skipped,
                           len(eligible), baselined, args.max_ops)
    print(json.dumps(summary, ensure_ascii=False, indent=2))
    print(f"报告：{args.out_dir / 'report.md'} / {args.out_dir / 'report.json'}")

    if args.write_families:
        params = {}
        for raw in args.path_param:
            name, _, value = raw.partition("=")
            params[name] = value
        picked, write_skipped = classify_write_operations(doc)
        write_records = [
            check_write_operation(doc, args.base_url, path, op, args.timeout, params,
                                  args.auth_token, args.forbidden_token)
            for path, op, _ in picked
        ]
        attempted = [r for r in write_records if "skipped" not in r]
        violated = [r for r in attempted if r["violations"]]
        write_summary = {
            "write_family_operations": len(picked),
            "attempted": len(attempted),
            "skipped_by_reason": {
                "path_param_missing": len(write_records) - len(attempted),
                **dict(sorted(write_skipped.items())),
            },
            "passed": len(attempted) - len(violated),
            "violations": len(violated),
        }
        print(json.dumps(write_summary, ensure_ascii=False, indent=2))
        args.out_dir.mkdir(parents=True, exist_ok=True)
        (args.out_dir / "write_ops_report.json").write_text(
            json.dumps({"summary": write_summary, "records": write_records},
                       ensure_ascii=False, indent=2) + "\n",
            encoding="utf-8")
        if args.fail_on_new and violated:
            return 1

    if args.check_missing_required:
        picked, missing_skipped = classify_required_param_operations(doc)
        limit_mr = len(picked) if args.max_ops == 0 else min(args.max_ops, len(picked))
        mr_records = [
            check_missing_required(args.base_url, path, method, names, place, args.timeout)
            for path, method, _, names, place in picked[:limit_mr]
        ]
        mr_violated = [r for r in mr_records if r["violations"]]
        mr_info = [r for r in mr_records if r.get("info")]
        mr_summary = {
            "required_param_operations": len(picked),
            "attempted": len(mr_records),
            "skipped_by_reason": dict(sorted(missing_skipped.items())),
            "passed": len(mr_records) - len(mr_violated),
            "violations": len(mr_violated),
            "info_2xx_design": len(mr_info),
        }
        print(json.dumps(mr_summary, ensure_ascii=False, indent=2))
        args.out_dir.mkdir(parents=True, exist_ok=True)
        (args.out_dir / "missing_required_report.json").write_text(
            json.dumps({"summary": mr_summary, "records": mr_records},
                       ensure_ascii=False, indent=2) + "\n",
            encoding="utf-8")
        if args.fail_on_new and mr_violated:
            return 1

    if args.fail_on_new and summary["violations_new"]:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
