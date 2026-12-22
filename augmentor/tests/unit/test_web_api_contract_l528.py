# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""T528 守卫：web 服务层调用 ↔ 后端路由的契约漂移必须为 0。

被检查的机器比对实现在 `scripts/check_web_api_contract.py`（可单独跑，带
`--self-test` 注入臂）。本用例把它当库调用，纳入 pytest 门禁：

- 前端 82 个唯一调用必须全部有后端路由（含 `api/main.py` 的 `/api/health`）；
- 同一路由的路径参数个数一致；
- 前端发出的查询参数名后端都认；
- 两条面都要有足够规模（防空扫恒真）；
- 自测臂：注入一条不存在的调用，必须被恰好点名。
"""

from __future__ import annotations

import importlib.util
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[2] / "scripts" / "check_web_api_contract.py"


def _load():
    spec = importlib.util.spec_from_file_location("check_web_api_contract", SCRIPT)
    assert spec and spec.loader, SCRIPT
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_frontend_calls_all_have_backend_routes():
    module = _load()
    diff = module.compare(module.frontend_calls(), module.backend_routes())

    # 反空转：两条面都得是真实规模，否则「没有差异」可能只是因为什么都没扫到。
    assert diff["front_count"] >= 80, diff["front_count"]
    assert diff["back_count"] >= 80, diff["back_count"]
    assert diff["missing"] == [], diff["missing"]
    assert diff["param_count"] == [], diff["param_count"]
    assert diff["query_names"] == [], diff["query_names"]


def test_the_checker_has_teeth():
    module = _load()
    assert module.self_test() == 0
