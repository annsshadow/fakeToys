# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t375：LLM-as-judge 质量维度（默认关闭 / fail-loud / 可证伪）。

注入假后端做 RED→GREEN：聚合正确、位置交换不一致被标记、无后端拒绝静默降级。
判据来自 docs/work/cross/research/2026-12-18-augmentor-online-benchmark.md 候选口径
与 t56/t55 的 fail-loud 教训。
"""

import pytest

from augmentor.exceptions import DataValidationError, ModelNotConfiguredError, QualityError
from augmentor.quality import QualityScorer


class FakeJudge:
    """按调用顺序返回预设响应的假后端（不联网、不引入依赖）。"""

    def __init__(self, responses):
        self.responses = list(responses)
        self.calls = []

    def generate(self, prompt, **kwargs):
        self.calls.append(prompt)
        return self.responses.pop(0)


def _fixed_scorer(monkeypatch, *, sem=0.5, rel=0.5, div=0.5, **kwargs):
    """固定三维分数的评分器，使 judge 混入总分的断言可精确。"""
    scorer = QualityScorer(**kwargs)
    scorer._model = "fallback"
    scorer._cross_encoder = "fallback"
    monkeypatch.setattr(scorer, "_calculate_semantic_similarity", lambda *a, **k: sem)
    monkeypatch.setattr(scorer, "_calculate_relevance", lambda *a, **k: rel)
    monkeypatch.setattr(scorer, "_calculate_diversity", lambda *a, **k: div)
    return scorer


def test_default_off_adds_no_judge_fields(monkeypatch):
    """默认关闭：总分与三维完全一致，judge 字段为空，零行为变化。"""
    result = _fixed_scorer(monkeypatch).score("q", "g", "a")
    assert result.total_score == pytest.approx(0.5)
    assert result.judge_score is None
    assert result.judge_reliable is None
    assert result.judge_evaluated is False


def test_enable_without_backend_fails_loud():
    """显式开启但无后端：拒绝静默空成功，立即出声。"""
    with pytest.raises(ModelNotConfiguredError):
        QualityScorer(enable_llm_judge=True)


def test_judge_consistent_blends_into_total(monkeypatch):
    """一致评分：judge 分数按权重混入总分，prompt 要求标量+理由。"""
    judge = FakeJudge(["0.90 | 好", "0.88 | 好"])
    result = _fixed_scorer(monkeypatch, enable_llm_judge=True, judge_backend=judge).score("q", "g", "a")
    assert result.judge_score == pytest.approx(0.90)
    assert result.judge_reliable is True
    assert result.judge_evaluated is True
    assert result.total_score == pytest.approx(0.8 * 0.5 + 0.2 * 0.9)
    assert len(judge.calls) == 2
    assert "0 到 1" in judge.calls[0]
    assert "理由" in judge.calls[0]


def test_judge_swap_inconsistent_marked_unreliable(monkeypatch):
    """位置交换不一致：标记 unreliable，judge 不污染总分。"""
    judge = FakeJudge(["0.90 | 好", "0.10 | 差"])
    result = _fixed_scorer(monkeypatch, enable_llm_judge=True, judge_backend=judge).score("q", "g", "a")
    assert result.judge_score == pytest.approx(0.90)
    assert result.judge_reliable is False
    assert result.total_score == pytest.approx(0.5)


def test_judge_garbage_response_fails_loud(monkeypatch):
    """响应无可解析标量：明确报错，绝不静默给 0。"""
    judge = FakeJudge(["无法评分"])
    scorer = _fixed_scorer(monkeypatch, enable_llm_judge=True, judge_backend=judge)
    with pytest.raises(QualityError):
        scorer.score("q", "g", "a")


def test_judge_out_of_range_fails_loud(monkeypatch):
    """分数越界（>1）：明确报错。"""
    judge = FakeJudge(["1.5 | 超范围"])
    scorer = _fixed_scorer(monkeypatch, enable_llm_judge=True, judge_backend=judge)
    with pytest.raises(QualityError):
        scorer.score("q", "g", "a")


def test_judge_batch_scores_carry_fields(monkeypatch):
    """批量评分：每条都带 judge 字段，逐条调用两次交换校验。"""
    judge = FakeJudge(["0.8 | 好", "0.8 | 好", "0.7 | 好", "0.7 | 好"])
    scorer = QualityScorer(enable_llm_judge=True, judge_backend=judge)
    scorer._model = "fallback"
    scorer._cross_encoder = "fallback"
    items = [
        {"original": "q1", "generated": "g1", "output": "a1"},
        {"original": "q2", "generated": "g2", "output": "a2"},
    ]
    results = scorer.batch_score(items)
    assert len(results) == 2
    assert [r.judge_score for r in results] == pytest.approx([0.8, 0.7])
    assert all(r.judge_reliable is True for r in results)
    assert all(r.judge_evaluated is True for r in results)
    assert len(judge.calls) == 4


def test_judge_config_validation():
    """构造参数校验沿用 validation 族坏值口径。"""
    backend = FakeJudge([])
    with pytest.raises(DataValidationError):
        QualityScorer(enable_llm_judge="yes", judge_backend=backend)
    with pytest.raises(DataValidationError):
        QualityScorer(judge_weight=-0.1)
    with pytest.raises(DataValidationError):
        QualityScorer(judge_swap_tolerance=2.0)


def test_judge_none_uses_default():
    """None 按『未显式传』回落到默认常量（非 or 回落，0.0 仍是合法权重）。"""
    scorer = QualityScorer(judge_weight=None, judge_swap_tolerance=None)
    assert scorer.judge_weight == pytest.approx(0.2)
    assert scorer.judge_swap_tolerance == pytest.approx(0.15)
