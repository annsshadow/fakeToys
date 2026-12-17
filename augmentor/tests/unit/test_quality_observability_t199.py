# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""T199：质量闸的两条可观测出口（被过滤条数 + 退化标记）。

背景：`QualityScorer.score()` 只有 `include_semantic` 一个开关臂；当
sentence-transformers 与 CrossEncoder 都不可用时，语义相似度与相关性两维
**同时**退化为 n-gram，而管道报告仍写 `quality_check: true`，被质量闸过滤掉的
条数完全不可见 —— 用户看到的是「成功但产物变少」。

本文件先于实现写就：在旧实现上，能力属性不存在（AttributeError）、报告里没有
新键（KeyError），因此每一条都是真判据而不是恒真断言。
"""

import asyncio
import json

import pytest

from augmentor.config import AppConfig
from augmentor.pipeline import AugmentorPipeline
from augmentor.quality import QualityScore, QualityScorer

ITEMS = [{"instruction": f"q{i}", "input": "", "output": f"a{i}"} for i in range(3)]

#: 每个种子产出的变体数（报告里的被过滤条数按它数）
VARIANTS_PER_SEED = 2

REPORT_KEYS = (
    "quality_filtered_count",
    "quality_degraded",
    "quality_degraded_dimensions",
    "quality_scoring_mode",
)


class _StubBackend:
    """返回固定两条变体的最小后端（同步/异步各一格）"""

    RESPONSE = '[{"instruction": "stub-1"}, {"instruction": "stub-2"}]'

    def generate(self, prompt, *args, **kwargs):
        return self.RESPONSE

    async def agenerate(self, prompt, *args, **kwargs):
        return self.RESPONSE


def _failed_score() -> QualityScore:
    """一条不通过的质量分（只用到 passed 那一格）"""
    return QualityScore(
        semantic_similarity=0.0, relevance=0.0, diversity=0.0,
        total_score=0.0, passed=False,
    )


@pytest.fixture
def files(tmp_path):
    src = tmp_path / "in.json"
    src.write_text(json.dumps(ITEMS, ensure_ascii=False), encoding="utf-8")
    return str(src), str(tmp_path / "out.json")


@pytest.fixture
def pipeline(monkeypatch, tmp_path):
    """最小可用管道：假后端 + 显式 fallback 的 cross-encoder（不下载模型）"""
    p = AugmentorPipeline(config=AppConfig())
    p.config.versioning.enabled = False
    p.config.vector.enabled = False
    p.model_backend = _StubBackend()
    # `_load_models` 只在槽位为 None 时加载：先把两格钉成 fallback，测试就不会
    # 去 import/下载真的模型（本机没装 sentence-transformers，与 conftest 的
    # force_fallback_model 同一口径）。
    p.quality_scorer._model = "fallback"
    p.quality_scorer._cross_encoder = "fallback"
    monkeypatch.setattr(p.checkpoint_manager, "get_progress", lambda *a, **k: None)
    return p


def _fail_every_score(monkeypatch, pipeline):
    """让每个变体都被质量闸挡下（条数因此可精确预期）"""
    monkeypatch.setattr(
        pipeline.quality_scorer, "score",
        lambda *a, **k: _failed_score(),
    )
    monkeypatch.setattr(
        pipeline.quality_scorer, "batch_score",
        lambda items, existing_generated=None, include_semantic=True: [
            _failed_score() for _ in items
        ],
    )


class TestScorerCapabilities:
    """第 1 条：QualityScorer 能回答「这一维是不是 fallback」"""

    def test_semantic_fallback_flag_reads_model_slot(self):
        scorer = QualityScorer()
        scorer._model = "fallback"
        assert scorer.semantic_fallback is True
        scorer._model = object()
        assert scorer.semantic_fallback is False

    def test_relevance_fallback_flag_reads_cross_encoder_slot(self):
        scorer = QualityScorer()
        scorer._cross_encoder = "fallback"
        assert scorer.relevance_fallback is True
        scorer._cross_encoder = object()
        assert scorer.relevance_fallback is False

    def test_degradation_names_each_dimension(self):
        scorer = QualityScorer()
        scorer._model = "fallback"
        scorer._cross_encoder = "fallback"
        assert scorer.degradation() == {
            "semantic_similarity": True,
            "relevance": True,
        }

    def test_degradation_before_load_is_not_degraded(self):
        """未加载时不许先报退化：能力结论只对已加载的槽位成立"""
        scorer = QualityScorer()
        assert scorer.degradation() == {
            "semantic_similarity": False,
            "relevance": False,
        }


class TestReportExposesGateOutcome:
    """第 2 条：两条报告路径都带被过滤条数与退化标记"""

    def test_serial_report_counts_filtered_variants(self, pipeline, files, monkeypatch):
        _fail_every_score(monkeypatch, pipeline)
        src, out = files
        report = pipeline.augment_dataset(
            src, out, use_checkpoint=False, use_quality_check=True,
            use_dedup=False, use_parallel=False,
        )
        expected = len(ITEMS) * VARIANTS_PER_SEED
        assert report["quality_filtered_count"] == expected
        assert report["output_count"] == 0

    def test_parallel_report_counts_filtered_variants(self, pipeline, files, monkeypatch):
        _fail_every_score(monkeypatch, pipeline)
        src, out = files
        report = pipeline.augment_dataset(
            src, out, use_checkpoint=False, use_quality_check=True,
            use_dedup=False, use_parallel=True,
        )
        assert report["quality_filtered_count"] == len(ITEMS) * VARIANTS_PER_SEED

    def test_async_report_counts_filtered_variants(self, pipeline, files, monkeypatch):
        _fail_every_score(monkeypatch, pipeline)
        src, out = files
        report = asyncio.run(pipeline.augment_async(
            src, out, use_checkpoint=False, use_quality_check=True,
            use_dedup=False,
        ))
        assert report["quality_filtered_count"] == len(ITEMS) * VARIANTS_PER_SEED

    def test_disabled_quality_reports_zero_and_disabled_mode(self, pipeline, files):
        src, out = files
        report = pipeline.augment_dataset(
            src, out, use_checkpoint=False, use_quality_check=False,
            use_dedup=False, use_parallel=False,
        )
        assert report["quality_filtered_count"] == 0
        assert report["quality_degraded"] is False
        assert report["quality_degraded_dimensions"] == []
        assert report["quality_scoring_mode"] == "disabled"
        # 既有键不受影响：这一阶段仍是「关」，产物仍是全量
        assert report["quality_check"] is False
        assert report["output_count"] == len(ITEMS) * VARIANTS_PER_SEED


class TestDegradedScoringIsVisible:
    """第 3 条：两维同时 fallback 时，报告必须说明这次是 n-gram 近似"""

    def test_both_dimensions_fallback_marks_ngram_approximation(self, pipeline, files, monkeypatch):
        _fail_every_score(monkeypatch, pipeline)
        src, out = files
        report = pipeline.augment_dataset(
            src, out, use_checkpoint=False, use_quality_check=True,
            use_dedup=False, use_parallel=False,
        )
        assert report["quality_check"] is True
        assert report["quality_degraded"] is True
        assert set(report["quality_degraded_dimensions"]) == {
            "semantic_similarity", "relevance",
        }
        assert report["quality_scoring_mode"] == "ngram_approximation"

    def test_one_dimension_fallback_marks_partial(self, pipeline, files, monkeypatch):
        _fail_every_score(monkeypatch, pipeline)
        pipeline.quality_scorer._model = "fallback"
        pipeline.quality_scorer._cross_encoder = object()
        src, out = files
        report = pipeline.augment_dataset(
            src, out, use_checkpoint=False, use_quality_check=True,
            use_dedup=False, use_parallel=False,
        )
        assert report["quality_degraded"] is True
        assert report["quality_degraded_dimensions"] == ["semantic_similarity"]
        assert report["quality_scoring_mode"] == "partial_ngram"

    def test_no_dimension_fallback_marks_model_mode(self, pipeline, files, monkeypatch):
        _fail_every_score(monkeypatch, pipeline)
        pipeline.quality_scorer._model = object()
        pipeline.quality_scorer._cross_encoder = object()
        src, out = files
        report = pipeline.augment_dataset(
            src, out, use_checkpoint=False, use_quality_check=True,
            use_dedup=False, use_parallel=False,
        )
        assert report["quality_degraded"] is False
        assert report["quality_degraded_dimensions"] == []
        assert report["quality_scoring_mode"] == "model"

    def test_async_report_carries_the_same_degradation_fields(self, pipeline, files, monkeypatch):
        _fail_every_score(monkeypatch, pipeline)
        src, out = files
        report = asyncio.run(pipeline.augment_async(
            src, out, use_checkpoint=False, use_quality_check=True,
            use_dedup=False,
        ))
        assert report["quality_degraded"] is True
        assert report["quality_scoring_mode"] == "ngram_approximation"

    def test_async_disabled_quality_reports_disabled_mode(self, pipeline, files):
        src, out = files
        report = asyncio.run(pipeline.augment_async(
            src, out, use_checkpoint=False, use_quality_check=False,
            use_dedup=False,
        ))
        assert report["quality_scoring_mode"] == "disabled"
        assert report["quality_filtered_count"] == 0
