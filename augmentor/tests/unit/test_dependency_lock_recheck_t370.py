# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t370 F5：validate_graph 的三类判决必须读锁内重装的权威账，而非旧快照。"""

import pytest

from augmentor.atomic_write import atomic_write_json
from augmentor.dependency import Dependency, DependencyManager
from augmentor.exceptions import DataValidationError


def _registered_pair(tmp_path):
    manager = DependencyManager(str(tmp_path / "registry"))
    a = manager.register_dataset("A", str(tmp_path / "a.json"), 1)
    b = manager.register_dataset("B", str(tmp_path / "b.json"), 1)
    return manager, a.dataset_id, b.dataset_id


def test_duplicate_appearing_in_lock_is_rejected(tmp_path, monkeypatch):
    """锁内重读恰好看见另一写者刚落的同向边 ⇒ 判「已存在」且不追加"""
    manager, a_id, b_id = _registered_pair(tmp_path)
    real_load = manager._load_dependencies
    once = {"done": False}

    def other_writer_won():
        rows = real_load()
        if not once["done"]:
            once["done"] = True
            rows.append(Dependency(
                source_dataset=a_id, target_dataset=b_id,
                dependency_type="merged", description="other writer",
            ))
            # 模拟另一个进程已经把这支边落盘（不是一个只在内存里的幻影）
            atomic_write_json(manager._dependencies_file, [r.to_dict() for r in rows])
        return rows

    monkeypatch.setattr(manager, "_load_dependencies", other_writer_won)
    with pytest.raises(DataValidationError, match="依赖边已存在"):
        manager.add_dependency(a_id, b_id, "derived", "", validate_graph=True)
    assert len(DependencyManager(str(tmp_path / "registry")).get_dependencies(a_id)) == 1


def test_endpoint_unregistered_in_lock_is_rejected(tmp_path, monkeypatch):
    """锁内重读恰好看见端点已被另一写者注销 ⇒ 判「不存在」且不写悬空边"""
    manager, a_id, b_id = _registered_pair(tmp_path)
    real_load = manager._load_datasets
    once = {"done": False}

    def other_writer_removed_b():
        rows = real_load()
        if not once["done"]:
            once["done"] = True
            rows.pop(b_id, None)
        return rows

    monkeypatch.setattr(manager, "_load_datasets", other_writer_removed_b)
    with pytest.raises(DataValidationError, match="数据集不存在: " + b_id):
        manager.add_dependency(a_id, b_id, "derived", "", validate_graph=True)
    assert DependencyManager(str(tmp_path / "registry")).get_dependencies(a_id) == []
