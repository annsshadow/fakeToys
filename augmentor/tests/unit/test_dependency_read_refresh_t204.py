# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""T204：`DependencyManager` 的读侧快照过期（换族之后的下一处一致性问题）。

**缺陷形状**：`__init__` 把 `datasets.json` / `dependencies.json` 整份读进
`self._datasets` / `self._dependencies`。三处写点（register / add / remove）在
L290 已收进目录锁内「重读 → 改 → 写回」，但**读侧入口一个都不刷新**：一只先构造
的实例在别人登记、注销或建边之后仍报旧账。API 每请求新建实例掩盖了它，SDK /
CLI 里的长生命周期实例（以及同进程里两只管理器）直接读到过期答案。

下面每条断言都先于实现写就：在旧实现上，读侧返回的是构造那一刻的快照。
"""

import pytest

from augmentor.dependency import DependencyManager


@pytest.fixture
def registry(tmp_path):
    """一份不落进仓库的临时注册表目录（构造本身不建目录）"""
    return str(tmp_path / "registry")


class TestReadSideRefresh:
    """读入口必须看见别的实例已经落盘的变更"""

    def test_dataset_registered_by_another_instance_is_visible(self, registry):
        reader = DependencyManager(registry)
        writer = DependencyManager(registry)

        info = writer.register_dataset("ds", "data/ds.json", 3)

        assert reader.get_dataset(info.dataset_id) is not None, (
            "先构造的读者看不见别人刚登记的数据集 ⇒ 读侧仍是构造时的快照"
        )
        assert [d.dataset_id for d in reader.list_datasets()] == [info.dataset_id]

    def test_dataset_removed_by_another_instance_disappears(self, registry):
        writer = DependencyManager(registry)
        info = writer.register_dataset("ds", "data/ds.json", 3)
        reader = DependencyManager(registry)
        assert reader.get_dataset(info.dataset_id) is not None  # 构造时确实看见

        assert writer.remove_dataset(info.dataset_id) is True

        assert reader.get_dataset(info.dataset_id) is None, (
            "注销之后读者仍报得出幽灵数据集 ⇒ 快照没有刷新"
        )
        assert reader.list_datasets() == []

    def test_dependency_added_by_another_instance_is_visible(self, registry):
        reader = DependencyManager(registry)
        writer = DependencyManager(registry)

        writer.add_dependency("src", "tgt", "derived")

        assert [d.target_dataset for d in reader.get_dependencies("src")] == ["tgt"]

    def test_graph_and_validation_use_the_refreshed_snapshot(self, registry):
        reader = DependencyManager(registry)
        writer = DependencyManager(registry)
        writer.add_dependency("ghost_src", "ghost_tgt", "derived")

        graph = reader.get_dependency_graph()
        assert graph["nodes"] == []
        assert graph["edges"] == [
            {"source": "ghost_src", "target": "ghost_tgt", "type": "derived"}
        ]

        issues = reader.validate_dependencies()
        assert {i["type"] for i in issues} == {"missing_source", "missing_target"}

    def test_cycle_detection_sees_edges_from_another_instance(self, registry):
        reader = DependencyManager(registry)
        writer = DependencyManager(registry)
        writer.add_dependency("a", "b", "derived")
        writer.add_dependency("b", "a", "derived")

        types = [i["type"] for i in reader.validate_dependencies()]
        assert types.count("cycle") == 1, types
        # 两个端点都没登记 ⇒ 同一次校验里也报 missing_*；环必须被看见
        assert {"missing_source", "missing_target"} <= set(types)


class TestReadsStayReadOnly:
    """刷新不许把只读面变成写面（与 A307 / L249 同一判据）"""

    def test_refreshing_a_missing_registry_creates_nothing(self, registry, tmp_path):
        manager = DependencyManager(registry)

        assert manager.list_datasets() == []
        assert manager.get_dependencies("ghost") == []
        assert manager.get_dependency_graph() == {"nodes": [], "edges": []}
        assert not (tmp_path / "registry").exists(), "读入口把注册表目录建出来了"

    def test_read_refresh_replaces_a_manually_staled_snapshot(self, registry):
        """读入口以磁盘为准：内存快照被外部弄旧之后，读一次就要回到最新账"""
        writer = DependencyManager(registry)
        info = writer.register_dataset("ds", "data/ds.json", 1)
        reader = DependencyManager(registry)
        reader._datasets = {}

        assert [d.dataset_id for d in reader.list_datasets()] == [info.dataset_id]
