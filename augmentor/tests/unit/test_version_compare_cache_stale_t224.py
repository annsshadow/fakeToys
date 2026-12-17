# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""T224：版本比较缓存从不失效（读侧快照过期族的遗留格）。

`DatasetVersionManager.compare_versions` 把结果按 "a:b" 缓存，却没有任何
失效面。版本编号会**复用**：删掉最后一版再建，`_generate_version_number`
从剩下的最后一版加一，于是新版本顶着旧 id、装着不同数据，而缓存照旧回答。
另一只实例删掉版本之后，本实例也会从缓存交出一份结论，而不是像未命中时
那样抛 FileNotFoundError。

修法是读索引时发现版本账变了就清缓存：缓存仍然命中（第三支钉住），
只是不再跨「账本变了」那一步。
"""

import pytest

from augmentor.version_control import DatasetVersionManager


@pytest.fixture
def manager(tmp_path):
    return DatasetVersionManager(str(tmp_path / "versions"))


def test_recreated_version_is_not_answered_from_stale_cache(manager):
    a = manager.create_version([{"instruction": "alpha"}], "a")
    b = manager.create_version([{"instruction": "beta"}], "b")
    first = manager.compare_versions(a.version_id, b.version_id)
    assert first["only_in_a"] == ["alpha"]

    manager.delete_version(b.version_id)
    b2 = manager.create_version(
        [{"instruction": "alpha"}, {"instruction": "gamma"}], "b2"
    )
    assert b2.version_id == b.version_id, "前提：删掉最后一版后编号被复用"

    second = manager.compare_versions(a.version_id, b2.version_id)
    assert second["only_in_a"] == [], "新版本含 alpha ⇒ 旧结论只可能来自缓存"
    assert second["only_in_b"] == ["gamma"]


def test_another_instance_deletion_is_not_hidden_by_cache(tmp_path):
    versions = str(tmp_path / "versions")
    writer = DatasetVersionManager(versions)
    reader = DatasetVersionManager(versions)
    a = writer.create_version([{"instruction": "alpha"}], "a")
    b = writer.create_version([{"instruction": "beta"}], "b")
    reader.compare_versions(a.version_id, b.version_id)

    writer.delete_version(b.version_id)

    with pytest.raises(FileNotFoundError):
        reader.compare_versions(a.version_id, b.version_id)


def test_cache_still_hits_when_nothing_changed(manager, monkeypatch):
    """修法不能退化成「干脆不缓存」"""
    a = manager.create_version([{"instruction": "alpha"}], "a")
    b = manager.create_version([{"instruction": "beta"}], "b")
    calls = []
    original = manager.load_version
    monkeypatch.setattr(
        manager, "load_version",
        lambda version_id: calls.append(version_id) or original(version_id),
    )

    manager.compare_versions(a.version_id, b.version_id)
    manager.compare_versions(a.version_id, b.version_id)

    assert len(calls) == 2, "一对版本只该读一次磁盘（两次比较 ⇒ 两版各一次）"
