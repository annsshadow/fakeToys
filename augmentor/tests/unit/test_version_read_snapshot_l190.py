# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""T190：版本索引的**读侧**必须看到别的写者刚落下的那一份。

`DatasetVersionManager.create_version` / `set_current_version` / `delete_version`
都在 `path_lock` 里重读索引再改，但 `get_version()` / `list_versions()` /
`get_current_version()` 拿的是构造那一刻的 `self._index` 快照。长 lived 的
管理器（SDK 调用方复用一只实例，或一只实例在批量流程里被别的写者插入操作）：
别人建完 / 删完 / 切完版本之后，读侧会

* `list_versions()` 报得出已删的幽灵版本、看不到新建的版本；
* `get_version()` 对已删版本仍交出元数据、对新版本报「不存在」；
* `get_current_version()` 交出过期的 current 指针。

这里用「同一版本目录上两只管理器」把窗口钉住（不依赖并发时序）：旧实现必红，
修复后必绿。与 backup.py 的 `_reload_index` 是同一族缺陷。
"""

from augmentor.version_control import DatasetVersionManager


def _items(tag):
    return [{"instruction": tag, "input": "", "output": tag}]


def test_held_manager_sees_version_created_by_another_manager(tmp_path):
    """写侧重读不会顺手更新别人的内存账：读侧必须自己重读。"""
    versions_dir = str(tmp_path / "versions")
    held = DatasetVersionManager(versions_dir)
    assert held.list_versions() == []

    other = DatasetVersionManager(versions_dir)
    created = other.create_version(_items("fresh"), "fresh")

    assert [row["version_id"] for row in held.list_versions()] == [created.version_id]
    assert held.get_version(created.version_id) is not None
    assert held.get_current_version() == created.version_id


def test_held_manager_does_not_resurrect_deleted_version(tmp_path):
    """索引行已经摘掉的版本，旧管理器的读侧不许再报它还在。"""
    versions_dir = str(tmp_path / "versions")
    seed = DatasetVersionManager(versions_dir)
    created = seed.create_version(_items("gone"), "gone")

    held = DatasetVersionManager(versions_dir)
    assert [row["version_id"] for row in held.list_versions()] == [created.version_id]

    assert seed.delete_version(created.version_id) is True

    assert held.list_versions() == []
    assert held.get_version(created.version_id) is None
    assert held.get_current_version() is None


def test_held_manager_sees_current_version_switched_by_another_manager(tmp_path):
    """current 指针被别的写者切走后，旧管理器的读侧不许继续报旧的。"""
    versions_dir = str(tmp_path / "versions")
    seed = DatasetVersionManager(versions_dir)
    v1 = seed.create_version(_items("one"), "v1")
    v2 = seed.create_version(_items("two"), "v2")

    held = DatasetVersionManager(versions_dir)
    assert held.get_current_version() == v2.version_id

    assert seed.set_current_version(v1.version_id) is True

    assert held.get_current_version() == v1.version_id
