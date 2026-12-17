# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""T190：读侧快照过期族的下一处 —— `QualityTrendTracker` 的历史只读一次。

**缺陷形状**：本类在构造时把 `trend.json` 整份读进 `_trend_history`，之后任何
方法都不再刷新。同一份存储上的第二只 tracker（另一个 SDK 调用方、另一个进程、
或 API 与 CLI 并存）因此：

1. **读的是旧账**：别人刚记的条目在 `get_trend_for_metric` / `generate_trend_report`
   里看不见；
2. **写会把别人抹掉**：`record_quality_metrics` 在旧账上追加一条再整份写回，
   盘上只剩「旧账 + 自己这条」，别人那条永久丢失（lost update）。

与 backup / version_control 的 `_reload_index` 同一族：修法是读侧（以及写前的
读-改-写）在锁内重读磁盘最新账。下面每条断言都先于实现写就，在旧实现上应当红。
"""

import json

from augmentor.quality_trend import QualityTrendTracker


def _names_on_disk(path) -> list:
    """盘上历史里的数据集名（按写入顺序）"""
    return [e["dataset_name"] for e in json.loads(path.read_text(encoding="utf-8"))["trends"]]


class TestStaleHistorySnapshot:
    """构造时缓存、之后不再刷新 ⇒ 读旧账 + 丢更新"""

    def test_second_tracker_does_not_erase_the_first_entry(self, tmp_path):
        """两只 tracker 各记一条：盘上必须两条都在（旧实现只剩后一条）"""
        path = tmp_path / "trend.json"
        first = QualityTrendTracker(storage_path=str(path))
        second = QualityTrendTracker(storage_path=str(path))

        first.record_quality_metrics("ds_first", {"quality": 0.1})
        second.record_quality_metrics("ds_second", {"quality": 0.2})

        assert _names_on_disk(path) == ["ds_first", "ds_second"], (
            "第二只 tracker 用构造时的旧账整份写回 ⇒ 第一条被抹掉"
        )

    def test_reads_see_entries_recorded_by_another_tracker(self, tmp_path):
        """先构造的读者必须看得见别的 tracker 后来记的条目（旧实现恒空）"""
        path = tmp_path / "trend.json"
        reader = QualityTrendTracker(storage_path=str(path))
        writer = QualityTrendTracker(storage_path=str(path))

        writer.record_quality_metrics("ds_new", {"quality": 0.9})

        assert [t["dataset_name"] for t in reader.get_trend_for_metric("quality")] == ["ds_new"]
        assert reader.generate_trend_report()["status"] == "ok"

    def test_reader_sees_rollback_to_an_earlier_file_state(self, tmp_path):
        """外部把文件改回旧内容（运维回滚）时，读者也不许停在内存里那份新账"""
        path = tmp_path / "trend.json"
        tracker = QualityTrendTracker(storage_path=str(path))
        tracker.record_quality_metrics("ds_kept", {"quality": 0.5})
        kept = path.read_text(encoding="utf-8")
        tracker.record_quality_metrics("ds_rolled_back", {"quality": 0.6})

        path.write_text(kept, encoding="utf-8")

        assert [t["dataset_name"] for t in tracker.get_trend_for_metric("quality")] == ["ds_kept"]

    def test_no_storage_path_still_works_in_memory(self):
        """无落盘路径（纯内存）时刷新是无操作，既有行为一格不变"""
        tracker = QualityTrendTracker()
        tracker.record_quality_metrics("ds", {"quality": 0.5})
        tracker.record_quality_metrics("ds", {"quality": 0.6})
        assert len(tracker.get_trend_for_metric("quality")) == 2

    def test_missing_file_after_construction_keeps_memory(self, tmp_path):
        """文件在构造之后被删：刷新读到「不在」就停手，不许把内存账清空"""
        path = tmp_path / "trend.json"
        tracker = QualityTrendTracker(storage_path=str(path))
        tracker.record_quality_metrics("ds", {"quality": 0.5})
        path.unlink()

        assert len(tracker.get_trend_for_metric("quality")) == 1
        tracker.record_quality_metrics("ds2", {"quality": 0.6})
        assert _names_on_disk(path) == ["ds", "ds2"]

    def test_corrupt_file_appearing_later_is_quarantined_not_overwritten(self, tmp_path):
        """构造后文件才变坏：写前重读要走检疫，不许把坏文件直接覆盖掉（旧实现会）"""
        path = tmp_path / "trend.json"
        tracker = QualityTrendTracker(storage_path=str(path))
        path.write_text("{later-corrupt", encoding="utf-8")

        tracker.record_quality_metrics("ds", {"quality": 0.5})

        backups = list(tmp_path.glob("trend.json.corrupt-*"))
        assert len(backups) == 1
        assert "{later-corrupt" in backups[0].read_text(encoding="utf-8")
        assert _names_on_disk(path) == ["ds"]

    def test_unquarantineable_corrupt_file_is_not_retried(self, tmp_path, monkeypatch):
        """检疫都失败（禁写标记）时刷新不再反复尝试，原文件逐字保留"""
        path = tmp_path / "trend.json"
        path.write_text("{corrupt-locked", encoding="utf-8")
        original = path.read_text(encoding="utf-8")

        def boom(self, target=None):
            raise OSError("file locked")

        monkeypatch.setattr(type(path), "rename", boom)
        monkeypatch.setattr(type(path), "read_bytes",
                            lambda self: (_ for _ in ()).throw(PermissionError("复制源被拒")))

        tracker = QualityTrendTracker(storage_path=str(path))
        assert tracker._corrupt_unquarantined is True
        tracker.record_quality_metrics("ds", {"quality": 0.5})

        assert path.read_text(encoding="utf-8") == original
        assert len(tracker.get_trend_for_metric("quality")) == 1
