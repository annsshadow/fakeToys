# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t370 F5：建边路由锁外预检与 sdk 写临界区之间的并发重复边守卫。

旧形状：`api/routes/system_ops.py::dependency_add_edge` 在 `path_lock` 外做
端点存在 / 自环 / 同向重复预检，`augmentor/dependency.py::DependencyManager.add_dependency`
在锁内只做「重读 → 追加 → 写回」而不复检 ⇒ 两支请求可以各自通过锁外预检，
然后先后落盘成两条同向重复边（两人都回 200）。

本用例用栅栏让两支请求**都跑完锁外预检**、再一起进入写临界区：旧代码稳定产出
2 条重复边（RED），把三类判决收进同一把锁后第二支必落 400「依赖边已存在」
且盘上只剩 1 条（GREEN）。
"""

import json
import threading
from concurrent.futures import ThreadPoolExecutor

from fastapi.testclient import TestClient

from augmentor.dependency import DependencyManager


def _env(tmp_path, monkeypatch):
    monkeypatch.setenv("AUGMENTOR_DATA_ROOTS", str(tmp_path))
    from api.main import app

    reg = tmp_path / "registry"
    manager = DependencyManager(str(reg))
    a = manager.register_dataset("A", str(tmp_path / "a.json"), 1)
    b = manager.register_dataset("B", str(tmp_path / "b.json"), 1)
    return TestClient(app), {"registry_path": "registry"}, reg, a.dataset_id, b.dataset_id


def _post_edge(client, params, source, target, dependency_type):
    return client.post(
        "/api/system/dependency/edges",
        params=params,
        json={
            "source_dataset": source,
            "target_dataset": target,
            "dependency_type": dependency_type,
        },
    )


def test_concurrent_add_edge_rejects_duplicate_inside_lock(tmp_path, monkeypatch):
    """两支交错请求同建一条边：恰好一次 200，另一条 400 且盘上不重复"""
    client, params, reg, a_id, b_id = _env(tmp_path, monkeypatch)

    original = DependencyManager.add_dependency
    barrier = threading.Barrier(2, timeout=15)

    def after_route_precheck(self, *args, **kwargs):
        # 两支请求都通过了路由面的锁外快照检查后，才同时进入写临界区
        barrier.wait()
        return original(self, *args, **kwargs)

    monkeypatch.setattr(DependencyManager, "add_dependency", after_route_precheck)
    try:
        with ThreadPoolExecutor(max_workers=2) as pool:
            responses = list(
                pool.map(
                    lambda dtype: _post_edge(client, params, a_id, b_id, dtype),
                    ("derived", "merged"),
                )
            )
    finally:
        monkeypatch.setattr(DependencyManager, "add_dependency", original)

    codes = sorted(r.status_code for r in responses)
    assert codes == [200, 400], [(r.status_code, r.text) for r in responses]
    rejected = next(r for r in responses if r.status_code == 400)
    assert "依赖边已存在" in rejected.json()["detail"]

    rows = json.loads((reg / "dependencies.json").read_text(encoding="utf-8"))
    same_pair = [
        r for r in rows
        if (r["source_dataset"], r["target_dataset"]) == (a_id, b_id)
    ]
    assert len(same_pair) == 1, same_pair
