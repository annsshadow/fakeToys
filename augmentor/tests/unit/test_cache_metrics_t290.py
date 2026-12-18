# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""T290：缓存命中/未命中必须可读（无界缓存要有意，有界缓存也要有出口）。

盘点后选两处：`DiskCache`（模型响应缓存，原先只有容量/条数，没有命中读数）与
`PreviewGenerator._preview_cache`（t268 封顶之后仍不知道有没有命中）。
`MemoryCache` 已有 `stats`，本文件对它的既有口径只做回归断言。

这些断言先于实现写就：旧代码上 `stats` 缺键 / `cache_stats` 不存在，必然红。
"""

from augmentor.cache import DiskCache, MemoryCache
from augmentor.preview import PreviewGenerator


def _items(n: int = 3):
    return [{"instruction": f"q{i}", "output": "a"} for i in range(n)]


class TestDiskCacheMetrics:
    """DiskCache 的命中/未命中出口"""

    def test_hits_and_misses_are_counted(self, tmp_path):
        cache = DiskCache(str(tmp_path / "dc"))
        cache.set("k", {"v": 1})

        assert cache.get("k") == {"v": 1}   # 命中
        assert cache.get("absent") is None  # 未命中

        stats = cache.stats
        assert stats["hits"] == 1
        assert stats["misses"] == 1
        assert stats["hit_rate"] == 0.5
        # 既有键一格未动
        assert stats["entries"] == 1

    def test_expired_entry_counts_as_a_miss_not_a_hit(self, tmp_path):
        cache = DiskCache(str(tmp_path / "dc"))
        cache.set("k", 1, ttl=-1)

        assert cache.get("k") is None

        stats = cache.stats
        assert stats["hits"] == 0
        assert stats["misses"] == 1

    def test_unreadable_value_counts_as_a_miss(self, tmp_path):
        cache = DiskCache(str(tmp_path / "dc"))
        cache.set("k", 1)
        cache._get_cache_path("k").write_text("{not-json", encoding="utf-8")

        assert cache.get("k") is None
        assert cache.stats["hits"] == 0
        assert cache.stats["misses"] == 1

    def test_clear_resets_the_counters(self, tmp_path):
        cache = DiskCache(str(tmp_path / "dc"))
        cache.set("k", 1)
        cache.get("k")
        cache.get("absent")

        cache.clear()

        stats = cache.stats
        assert (stats["hits"], stats["misses"]) == (0, 0)

    def test_memory_cache_stats_shape_is_unchanged(self):
        """回归：MemoryCache 的出口不动（另一处修法不许改它的键）"""
        cache = MemoryCache(max_size=2)
        cache.set("a", 1)
        cache.get("a")
        cache.get("b")

        assert cache.stats == {
            "size": 1, "max_size": 2, "hits": 1, "misses": 1, "hit_rate": 0.5,
        }


class TestPreviewCacheMetrics:
    """PreviewGenerator 的命中/未命中出口"""

    def test_counts_hit_and_miss(self):
        previewer = PreviewGenerator()
        items = _items()

        previewer.preview(items, "jsonl")   # miss
        previewer.preview(items, "jsonl")   # hit

        stats = previewer.cache_stats
        assert stats["hits"] == 1
        assert stats["misses"] == 1
        assert stats["hit_rate"] == 0.5
        assert stats["entries"] == 1
        assert stats["max_entries"] == 32

    def test_stats_before_any_preview_are_zero_without_creating_the_cache(self):
        previewer = PreviewGenerator()

        stats = previewer.cache_stats

        assert (stats["entries"], stats["hits"], stats["misses"]) == (0, 0, 0)
        assert not hasattr(previewer, "_preview_cache"), (
            "只是读统计就不该把缓存建出来（出口不许有副作用）"
        )

    def test_metrics_do_not_grow_the_cache(self):
        """计数器是标量，不随请求累积对象；缓存仍受 t268 的上限约束"""
        previewer = PreviewGenerator()
        for _ in range(50):
            previewer.preview(_items(1), "jsonl", preview_size=1)  # miss
            previewer.preview(_items(1), "jsonl", preview_size=1)  # hit

        stats = previewer.cache_stats
        assert stats["entries"] <= stats["max_entries"]
        # 首次未命中，其余 99 次同键全是命中
        assert (stats["hits"], stats["misses"]) == (99, 1)
        assert stats["hits"] + stats["misses"] == 100
