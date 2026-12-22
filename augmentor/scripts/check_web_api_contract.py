#!/usr/bin/env python3
# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Web 服务层调用 ↔ 后端路由的契约漂移检查（T528）。

判据是**机器比对**，不是猜：

1. 从 `web/src/services/api.ts` 提取所有 `api.<verb>('<路径>')`（含模板串），
   把 `${...}` 归一成 `:p`，同时收下路径参数个数、查询参数名（`params: {...}`
   与路径里的 `?k=`）。
2. 从 `api/routes/*.py` 的 `@router.<verb>` 与 `api/main.py` 的 `@app.<verb>`
   提取路由；`/api` 前缀去掉（前端 axios 的 baseURL 是 `/api`），`{...}` 同样
   归一成 `:p`，并从 handler 签名里取「客户端可传的查询参数名」。
3. 输出三类差异：
   - 前端调用没有对应路由（真断链）；
   - 同一路由的路径参数个数不同；
   - 前端发了后端不认的查询参数名。

响应字段那一维不在这里重复：web 侧 `src/schemas/main-schemas.conformance.test.ts`
已经从后端源码实推 response_model 并逐字段对账 zod schema。

用法（在 augmentor/ 下）：

    python scripts/check_web_api_contract.py          # 打印报告；有真断链则退出 1
    python scripts/check_web_api_contract.py --self-test   # 注入一条假调用，必须被点名为 missing

门禁接线：`tests/unit/test_web_api_contract_l528.py` 把它当库调用，纳入 pytest。
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

VERBS = {"get": "GET", "post": "POST", "put": "PUT", "delete": "DELETE", "patch": "PATCH"}
API_TS = ROOT / "web" / "src" / "services" / "api.ts"
ROUTE_DIR = ROOT / "api" / "routes"
MAIN_PY = ROOT / "api" / "main.py"


def _balanced(text: str, start: int, open_ch: str = "(", close_ch: str = ")") -> str:
    depth = 0
    for i in range(start, len(text)):
        if text[i] == open_ch:
            depth += 1
        elif text[i] == close_ch:
            depth -= 1
            if depth == 0:
                return text[start:i + 1]
    return text[start:]


def frontend_calls(api_ts: str = None) -> list[dict]:
    """提取前端 HTTP 调用：方法、归一化路径、路径参数数、查询参数名、行号。"""
    text = api_ts if api_ts is not None else API_TS.read_text(encoding="utf-8")
    calls = []
    for m in re.finditer(r"api\.(get|post|put|delete|patch)\(\s*([`'\"])(.*?)\2", text, re.S):
        verb, raw = VERBS[m.group(1)], m.group(3)
        call_open = text.rfind("(", 0, m.start(3))
        args = _balanced(text, call_open)
        query = set(re.findall(r"[?&]([A-Za-z_]\w*)\s*=", raw))
        for block in re.findall(r"params:\s*\{([^}]*)\}", args, re.S):
            query |= set(re.findall(r"([A-Za-z_]\w*)\s*:", block))
        bare = raw.split("?", 1)[0]
        calls.append({
            "verb": verb,
            "path": re.sub(r"\$\{[^}]+\}", ":p", bare).rstrip("/") or "/",
            "params": bare.count("${"),
            "query": query,
            "line": text[:m.start()].count("\n") + 1,
        })
    return calls


def _query_params(signature: str, path_names: set[str]) -> set[str]:
    """handler 签名里客户端可传的查询参数名（排除路径/请求体/依赖/基础设施）。"""
    found = set()
    for raw in signature.split(","):
        raw = raw.strip()
        if ":" not in raw:
            continue
        name, rest = raw.split(":", 1)
        name = name.strip()
        if not name or name in path_names or name in {"self", "pool", "session", "db"}:
            continue
        if any(marker in rest for marker in ("Depends(", "Body(", "Path(", "Request", "Config", "Model")):
            continue
        found.add(name)
    return found


def backend_routes(route_dir: Path = None, main_py: Path = None) -> list[dict]:
    """提取后端路由：方法、归一化路径、查询参数名、文件、行号。"""
    routes = []
    sources = []
    for path in sorted((route_dir or ROUTE_DIR).glob("*.py")):
        sources.append((path, r"@router\.(get|post|put|delete|patch)\("))
    if (main_py or MAIN_PY).exists():
        sources.append((main_py or MAIN_PY, r"@app\.(get|post|put|delete|patch)\("))
    for path, pattern in sources:
        text = path.read_text(encoding="utf-8")
        for m in re.finditer(pattern + r"\s*\n?\s*[\"']([^\"']+)[\"']", text):
            verb, raw = VERBS[m.group(1)], m.group(2)
            bare = raw[4:] if raw.startswith("/api") else raw
            path_names = set(re.findall(r"\{([^}]+)\}", raw))
            handler = re.search(r"async def \w+\((.*?)\)\s*(?:->|:)", text[m.end():], re.S)
            query = _query_params(handler.group(1), path_names) if handler else set()
            routes.append({
                "verb": verb,
                "path": re.sub(r"\{[^}]+\}", ":p", bare).rstrip("/") or "/",
                "query": query,
                "file": path.name,
                "line": text[:m.start()].count("\n") + 1,
            })
    return routes


def compare(front: list[dict], back: list[dict]) -> dict:
    """三类差异（missing / param_count / query_names）。"""
    back_map: dict[tuple, list[dict]] = {}
    for route in back:
        back_map.setdefault((route["verb"], route["path"]), []).append(route)
    front_map: dict[tuple, list[dict]] = {}
    for call in front:
        front_map.setdefault((call["verb"], call["path"]), []).append(call)

    missing = sorted(set(front_map) - set(back_map))
    param_count = []
    query_names = []
    for key in sorted(set(front_map) & set(back_map)):
        accepted = set().union(*(route["query"] for route in back_map[key]))
        for call in front_map[key]:
            for route in back_map[key]:
                if call["params"] != route["path"].count(":p"):
                    param_count.append((key, call["line"], call["params"],
                                        route["file"], route["line"], route["path"].count(":p")))
            extra = call["query"] - accepted
            if extra:
                query_names.append((key, call["line"], sorted(extra), sorted(accepted)))
    return {
        "missing": missing,
        "param_count": param_count,
        "query_names": query_names,
        "unused_backend": sorted(set(back_map) - set(front_map)),
        "front_count": len(front_map),
        "back_count": len(back_map),
    }


def report(diff: dict) -> str:
    lines = [
        f"frontend calls {diff['front_count']} unique / backend routes {diff['back_count']} unique",
        f"missing frontend->backend: {len(diff['missing'])}",
    ]
    for item in diff["missing"]:
        lines.append(f"  MISSING {item}")
    lines.append(f"path parameter count mismatches: {len(diff['param_count'])}")
    for item in diff["param_count"]:
        lines.append(f"  COUNT {item}")
    lines.append(f"query name mismatches: {len(diff['query_names'])}")
    for item in diff["query_names"]:
        lines.append(f"  QUERY {item}")
    lines.append(f"backend routes with no frontend caller (info): {len(diff['unused_backend'])}")
    for item in diff["unused_backend"]:
        lines.append(f"  UNUSED {item}")
    return "\n".join(lines)


def self_test() -> int:
    """注入一条不存在的调用：比对必须恰好点名它。返回 0 表示有牙。"""
    front = frontend_calls() + [{"verb": "GET", "path": "/__injected_missing", "params": 0,
                                 "query": set(), "line": 0}]
    diff = compare(front, backend_routes())
    if diff["missing"] != [("GET", "/__injected_missing")]:
        print(f"::error::自测失败：注入的假调用没有被恰好点名：{diff['missing']}")
        return 1
    print("self-test OK: 注入的 GET /__injected_missing 被点名为 missing")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true", help="注入一条假调用，必须被点名为 missing")
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    diff = compare(frontend_calls(), backend_routes())
    print(report(diff))
    return 1 if diff["missing"] else 0


if __name__ == "__main__":
    raise SystemExit(main())
