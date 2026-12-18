# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""T366：版本内容寻址去重 + manifest（sha256 / parent）。

现状：每建一版就在版本目录里写一份全量 data.json，且 VersionInfo 没有
sha256 / parent 字段。目标：
- 同内容多版共享一份数据文件；
- manifest 记 sha256、parent（建版时的 current）与来源元数据；
- 旧版本目录（只有 data.json、没有 sha 字段）仍能 load_version；
- 并发建版不丢版本；
- 版本封顶/删除之后，没人引用的内容对象要被回收（A409 的保留上限必须真的省盘）。
"""

import json
import threading

from augmentor.versioning import VersionManager


def _object_files(manager):
    """objects/ 下已落盘的内容对象"""
    objects = manager.storage_dir / "objects"
    return sorted(objects.glob("*.json")) if objects.is_dir() else []


class TestContentAddressing:
    def test_same_content_shares_one_object_and_parent_is_recorded(self, tmp_path):
        manager = VersionManager(storage_dir=str(tmp_path))
        items = [{"instruction": "a", "output": "1"}]

        first = manager.create_version(items, label="first")
        second = manager.create_version(items, label="second")

        assert first.data_sha256 == second.data_sha256
        assert len(_object_files(manager)) == 1, "同内容两版应共享一份数据文件"
        assert first.parent_version is None, "第一版没有父版本"
        assert second.parent_version == first.version_id
        assert manager.load_version(first.version_id) == items
        assert manager.load_version(second.version_id) == items

    def test_different_content_gets_its_own_object(self, tmp_path):
        manager = VersionManager(storage_dir=str(tmp_path))

        a = manager.create_version([{"instruction": "a"}])
        b = manager.create_version([{"instruction": "b"}])

        assert a.data_sha256 != b.data_sha256
        assert len(_object_files(manager)) == 2
        assert b.parent_version == a.version_id

    def test_manifest_persists_sha_parent_and_source_metadata(self, tmp_path):
        manager = VersionManager(storage_dir=str(tmp_path))
        first = manager.create_version(
            [{"instruction": "a"}], metadata={"prompt": "p1", "model": "m1"})
        second = manager.create_version(
            [{"instruction": "b"}], metadata={"prompt": "p2", "model": "m1"})

        raw = json.loads(
            (tmp_path / second.version_id / "metadata.json").read_text(encoding="utf-8"))
        assert raw["data_sha256"] == second.data_sha256
        assert raw["parent_version"] == first.version_id
        assert raw["metadata"] == {"prompt": "p2", "model": "m1"}


class TestLegacyCompatibility:
    def test_legacy_version_directory_without_manifest_still_loads(self, tmp_path):
        """T366 之前落盘的版本：只有 data.json，没有 sha 字段"""
        legacy = tmp_path / "v_legacy"
        legacy.mkdir()
        items = [{"instruction": "old", "output": "1"}]
        (legacy / "data.json").write_text(json.dumps(items), encoding="utf-8")
        (legacy / "metadata.json").write_text(json.dumps({
            "version_id": "v_legacy",
            "label": "legacy",
            "description": "",
            "created_at": "2020-01-01T00:00:00",
            "item_count": len(items),
            "metadata": {},
        }), encoding="utf-8")

        manager = VersionManager(storage_dir=str(tmp_path))

        assert manager.load_version("v_legacy") == items
        assert manager.get_version_info("v_legacy").data_sha256 is None


class TestConcurrencyAndRetention:
    def test_concurrent_creates_keep_every_version(self, tmp_path):
        n = 20
        manager = VersionManager(storage_dir=str(tmp_path), max_versions=100)
        barrier = threading.Barrier(n)
        infos = [None] * n
        errors = []

        def worker(i):
            barrier.wait()
            try:
                infos[i] = manager.create_version([{"instruction": f"q{i}"}])
            except Exception as exc:  # noqa: BLE001 - 把并发错误带回主线程
                errors.append(exc)

        threads = [threading.Thread(target=worker, args=(i,)) for i in range(n)]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join()

        assert errors == []
        assert len(manager.list_versions()) == n, "并发建版丢了版本"
        for i, info in enumerate(infos):
            assert manager.load_version(info.version_id) == [{"instruction": f"q{i}"}]

    def test_prune_reclaims_unreferenced_objects(self, tmp_path):
        manager = VersionManager(storage_dir=str(tmp_path), max_versions=2)

        first = manager.create_version([{"instruction": "a"}])
        manager.create_version([{"instruction": "b"}])
        manager.create_version([{"instruction": "c"}])  # 触发封顶

        remaining = {v.version_id for v in manager.list_versions()}
        assert first.version_id not in remaining
        assert len(_object_files(manager)) == len(remaining), (
            "封顶之后没人引用的内容对象必须回收，否则 max_versions 封不住磁盘")

    def test_delete_reclaims_the_object_too(self, tmp_path):
        manager = VersionManager(storage_dir=str(tmp_path))
        keep = manager.create_version([{"instruction": "keep"}])
        doomed = manager.create_version([{"instruction": "doomed"}])
        assert len(_object_files(manager)) == 2

        assert manager.rollback(keep.version_id) is True
        manager.delete_version(doomed.version_id)

        assert len(_object_files(manager)) == 1
        assert manager.load_version(keep.version_id) == [{"instruction": "keep"}]
