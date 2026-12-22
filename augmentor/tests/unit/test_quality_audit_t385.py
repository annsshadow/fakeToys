# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later
"""T385：质量评分的可选审计轨迹（JSONL run log）。

取证结论（详见 docs/work/augmentor/notes/2026-12-19-004-quality-audit-trail.md）：
- 全仓没有完整的评分审计链路。唯一的持久化是断点的 quality_scores（只存总分，
  以条目下标为键；checkpoint.py:32 / :511-538），不是可审计的逐次 run log。
- 稳定输入标识：对 (original, generated, output, include_semantic) 的规范 JSON
  取 sha256（t366 证明内容哈希是本仓认的版本身份；这里不依赖那个实现，直接用标准库）。
- 默认关闭 = 零行为变化：audit_log_path 为 None 时不建目录、不写文件、不改返回值。

这些断言先于实现写就：旧代码没有 audit_log_path 参数，构造即 TypeError ⇒ 必红。
"""

import json
from pathlib import Path

import pytest

from augmentor.exceptions import QualityError
from augmentor.quality import QualityScorer


def _offline_scorer(**kwargs) -> QualityScorer:
    """不加载真实模型：两格槽位显式钉成 fallback（与其它 quality 用例同口径）"""
    scorer = QualityScorer(**kwargs)
    scorer._model = "fallback"
    scorer._cross_encoder = "fallback"
    return scorer


def _records(path: Path) -> list[dict]:
    if not path.exists():
        return []
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line]


class _BadJudge:
    """永远给不出可解析分数的 judge 后端（t375 的 QualityError 路径）"""

    def generate(self, prompt: str) -> str:
        return "我觉得还行"


class TestAuditDisabledByDefault:
    def test_default_writes_nothing(self, tmp_path):
        scorer = _offline_scorer()
        scorer.score("问题", "变体", "回答")
        scorer.batch_score([{"original": "问题", "generated": "变体", "output": "回答"}])

        assert list(tmp_path.iterdir()) == []

    def test_returned_score_is_unchanged_when_audit_is_on(self, tmp_path):
        """审计是旁路：开与不开，返回的 QualityScore 逐字段相同"""
        plain = _offline_scorer()
        audited = _offline_scorer(audit_log_path=str(tmp_path / "audit.jsonl"))

        a = plain.score("问题", "变体", "回答")
        b = audited.score("问题", "变体", "回答")

        assert a == b


class TestAuditRecords:
    def test_one_score_writes_exactly_one_complete_record(self, tmp_path):
        path = tmp_path / "audit.jsonl"
        scorer = _offline_scorer(audit_log_path=str(path))

        score = scorer.score("问题", "变体", "回答")

        records = _records(path)
        assert len(records) == 1
        record = records[0]
        for key in ("timestamp", "scorer_version", "key", "input_sha256",
                    "semantic_similarity", "relevance", "diversity", "total_score",
                    "passed", "judge_score", "judge_reliable", "judge_evaluated"):
            assert key in record, f"审计记录缺字段 {key}: {record}"
        assert len(record["input_sha256"]) == 64
        assert record["semantic_similarity"] == pytest.approx(score.semantic_similarity)
        assert record["relevance"] == pytest.approx(score.relevance)
        assert record["diversity"] == pytest.approx(score.diversity)
        assert record["total_score"] == pytest.approx(score.total_score)
        assert record["passed"] is score.passed
        assert record["judge_evaluated"] is False

    def test_input_hash_is_stable_for_the_same_input(self, tmp_path):
        one = _offline_scorer(audit_log_path=str(tmp_path / "a.jsonl"))
        two = _offline_scorer(audit_log_path=str(tmp_path / "b.jsonl"))

        one.score("问题", "变体", "回答")
        two.score("问题", "变体", "回答")
        other = _offline_scorer(audit_log_path=str(tmp_path / "c.jsonl"))
        other.score("问题", "另一个变体", "回答")

        first = _records(tmp_path / "a.jsonl")[0]
        second = _records(tmp_path / "b.jsonl")[0]
        third = _records(tmp_path / "c.jsonl")[0]
        assert first["input_sha256"] == second["input_sha256"]
        assert first["key"] == second["key"]
        assert third["input_sha256"] != first["input_sha256"]

    def test_repeated_identical_calls_do_not_grow_the_log(self, tmp_path):
        path = tmp_path / "audit.jsonl"
        scorer = _offline_scorer(audit_log_path=str(path))
        items = [{"original": "问题", "generated": "变体", "output": "回答"}]

        for _ in range(3):
            scorer.score("问题", "变体", "回答")
            scorer.batch_score(items)

        assert len(_records(path)) == 1

    def test_batch_writes_one_record_per_distinct_item(self, tmp_path):
        path = tmp_path / "audit.jsonl"
        scorer = _offline_scorer(audit_log_path=str(path))
        items = [
            {"original": "问题一", "generated": "变体一", "output": "回答一"},
            {"original": "问题二", "generated": "变体二", "output": "回答二"},
        ]

        scorer.batch_score(items)

        assert len(_records(path)) == 2

    def test_bad_judge_response_is_recorded_as_a_failure(self, tmp_path):
        path = tmp_path / "audit.jsonl"
        scorer = _offline_scorer(
            audit_log_path=str(path),
            enable_llm_judge=True,
            judge_backend=_BadJudge(),
        )

        with pytest.raises(QualityError):
            scorer.score("问题", "变体", "回答")

        records = _records(path)
        assert len(records) == 1
        assert records[0]["ok"] is False
        assert "无可解析的分数" in records[0]["error"]
        assert len(records[0]["input_sha256"]) == 64

    def test_unwritable_path_only_warns(self, tmp_path, caplog):
        """审计写不进去不能把一次成功的评分变成失败"""
        scorer = _offline_scorer(audit_log_path=str(tmp_path))  # 目录当文件打开必失败

        score = scorer.score("问题", "变体", "回答")

        assert score.total_score >= 0.0
        assert "质量审计写入失败" in caplog.text

    def test_dedupe_table_is_bounded(self, tmp_path, monkeypatch):
        import augmentor.quality as quality_module

        monkeypatch.setattr(quality_module, "_AUDIT_DEDUPE_MAX", 2)
        scorer = _offline_scorer(audit_log_path=str(tmp_path / "audit.jsonl"))
        for i in range(4):
            scorer.score(f"问题{i}", f"变体{i}", f"回答{i}")

        assert len(scorer._audit_keys) <= 2
