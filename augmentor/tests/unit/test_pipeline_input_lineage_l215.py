# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""增强产物 input 血缘（t416）：产物必须带回原始 seed 的 input。

旧实现把 `"input": ""` 写死在三处：
- `_parse_variants`（pipeline.py:215，生成变体时）
- `_filter_by_score`（:296，质量打分重建时）
- `augment_seed` 的质量重建分支（:922）

后果：产物只剩 instruction/output，无法回溯到哪条原始样本。
判据：同一 seed 生成/过滤/重建出的每条产物 input == seed input；seed 没有
input 字段时保持空串（不伪造）。
"""

import json
from types import SimpleNamespace

import pytest

from augmentor import AugmentorPipeline, load_config


@pytest.fixture
def pipeline(tmp_path, monkeypatch):
    from pathlib import Path

    ai_dir = Path(__file__).resolve().parent.parent.parent
    config = load_config(str(ai_dir / "config.yaml"))
    config.versioning.storage_dir = str(tmp_path / "versions")
    config.versioning.auto_snapshot = False
    instance = AugmentorPipeline(config)
    instance.version_manager.storage_dir = Path(str(tmp_path / "versions"))
    instance.checkpoint_manager.checkpoint_dir = Path(str(tmp_path / "checkpoints"))
    monkeypatch.chdir(tmp_path)
    return instance


class _FakeBackend:
    """最小模型后端：固定返回两条变体。"""

    def generate(self, _prompt: str) -> str:
        return json.dumps(
            [{"instruction": "变体一"}, {"instruction": "变体二"}], ensure_ascii=False
        )

    async def agenerate(self, _prompt: str) -> str:
        return self.generate(_prompt)


def test_parse_variants_keeps_seed_input(pipeline):
    raw = json.dumps([{"instruction": "变体一"}, {"instruction": "变体二"}], ensure_ascii=False)
    variants = pipeline._parse_variants(raw, "答案", "原始上下文")
    assert [v["input"] for v in variants] == ["原始上下文", "原始上下文"]


def test_parse_variants_without_seed_input_stays_empty(pipeline):
    """seed 没有 input 字段时不得伪造。"""
    raw = json.dumps([{"instruction": "变体一"}], ensure_ascii=False)
    variants = pipeline._parse_variants(raw, "答案")
    assert variants and variants[0]["input"] == ""


def test_generate_variants_carries_seed_input(pipeline):
    pipeline.model_backend = _FakeBackend()
    variants = pipeline._generate_variants(
        {"instruction": "原问题", "input": "原始上下文", "output": "原答案"}
    )
    assert variants, "fake backend 必须产出变体"
    assert {v["input"] for v in variants} == {"原始上下文"}


def test_filter_by_score_carries_seed_input(pipeline, monkeypatch):
    monkeypatch.setattr(
        pipeline.quality_scorer,
        "score",
        lambda *a, **k: SimpleNamespace(passed=True),
    )
    filtered = pipeline._filter_by_score(
        {"instruction": "原问题", "input": "原始上下文", "output": "原答案"},
        [{"instruction": "变体", "input": "", "output": "答案"}],
    )
    assert list(filtered) and filtered[0]["input"] == "原始上下文"


def test_augment_seed_quality_rebuild_carries_seed_input(pipeline, monkeypatch):
    pipeline.model_backend = _FakeBackend()
    # 质量闸全放行，专注断言「重建分支」的 input。
    monkeypatch.setattr(
        pipeline.quality_scorer,
        "filter_by_quality",
        lambda items, existing=None: items,
    )
    result = pipeline.augment_seed(
        {"instruction": "原问题", "input": "原始上下文", "output": "原答案"}
    )
    assert result, "质量重建分支必须产出结果"
    assert {r["input"] for r in result} == {"原始上下文"}
