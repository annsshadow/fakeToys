# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""T268：`PreviewGenerator` 的预览缓存没有上限，长生命周期实例只增不减。

`_preview_cache` 按「格式 + 条数 + 样本内容」建键：只要样本内容不同，每条都留
一份 ExportPreview（原始与转换后的样本都在里面），一生不淘汰。同仓的
MemoryCache、DiskCache 元数据、FAISS 查询缓存、模型响应缓存、生成缓存都各有
上限，这一只是漏网的那一格。

旧实现上第一支必红（200 次不同预览 ⇒ 200 条）；第二支钉住「修法不许是干脆
不缓存」。
"""

from augmentor.preview import PreviewGenerator


def _items(n: int, tag: str = "x"):
    return [{"instruction": f"{tag}{i}", "output": "a"} for i in range(n)]


def test_preview_cache_does_not_grow_without_bound():
    previewer = PreviewGenerator()
    for i in range(200):
        previewer.preview(_items(1, f"q{i}-"), "jsonl", preview_size=1)

    assert len(previewer._preview_cache) <= 32, (
        "预览缓存无界增长：长生命周期实例的内存与不同预览次数成正比"
    )


def test_cache_still_hits_for_the_same_key():
    """上限修法不能退化成「不缓存」：同键重复预览只留一条、结果不变"""
    previewer = PreviewGenerator()
    items = _items(3)

    first = previewer.preview(items, "jsonl")
    for _ in range(10):
        again = previewer.preview(items, "jsonl")

    assert len(previewer._preview_cache) == 1
    assert first.to_dict() == again.to_dict()


def test_injection_without_the_cap_the_cache_grows_again(monkeypatch):
    """注入反证：把上限拿掉（等价于回退修法）⇒ 同一批预览又长回 200 条

    它证明第一支的绿是由「封顶」这一条逻辑撑住的，而不是样本恰好太少。
    """
    import augmentor.preview as preview_module

    monkeypatch.setattr(preview_module, "PREVIEW_CACHE_MAX", 10 ** 9)
    previewer = PreviewGenerator()
    for i in range(200):
        previewer.preview(_items(1, f"q{i}-"), "jsonl", preview_size=1)

    assert len(previewer._preview_cache) == 200
