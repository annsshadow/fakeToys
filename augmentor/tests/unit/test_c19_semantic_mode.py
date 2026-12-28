# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""C19 — 语义嵌入真实实现 / 显式降级：写范围只覆盖 augmentor/semantic.py 公共接口。"""

from __future__ import annotations

import numpy as np
import pytest

from augmentor.exceptions import DataValidationError
from augmentor.semantic import (
    embed_texts,
    embed_texts_with_mode,
    semantic_mode,
    to_search_hits,
)


class FakeSentenceModel:
    def __init__(self, calls: list[list[str]] | None = None) -> None:
        self.calls = calls if calls is not None else []

    def encode(self, texts, **kwargs):
        self.calls.append(list(texts))
        matrix = np.zeros((len(texts), 4), dtype=np.float32)
        for i, text in enumerate(texts):
            matrix[i, 0] = len(text)
            matrix[i, 1] = 1.0 if "猫" in text else 0.0
            matrix[i, 2] = 1.0 if "狗" in text else 0.0
            matrix[i, 3] = 1.0
        return matrix


@pytest.fixture(autouse=True)
def _restore_env(monkeypatch):
    monkeypatch.delenv("AUGMENTOR_SEMANTIC_BACKEND", raising=False)
    yield


def test_hash_fallback_is_explicitly_degraded_without_model():
    vector, mode = embed_texts_with_mode(["一只猫", "一只狗"], dimension=8)
    assert mode == "hash_fallback"
    assert not vector.is_real_embedding
    assert set(vector.degraded_reasons) == {"model_unavailable"}
    assert vector.backend == "hash_fallback"
    assert vector.dimension == 8
    hits = to_search_hits(vector, "一只猫", top_k=1)
    assert hits[0]["degraded"] is True
    assert hits[0]["degraded_reasons"] == ["model_unavailable"]


def test_real_embedding_is_marked_real_and_callable(monkeypatch):
    fake = FakeSentenceModel()
    monkeypatch.setenv("AUGMENTOR_SEMANTIC_BACKEND", "sentence-transformers")
    monkeypatch.setattr("augmentor.semantic.load_sentence_model", lambda: fake)
    vector, mode = embed_texts_with_mode(["一只猫", "一只狗"], dimension=4)
    assert mode == "sentence-transformers"
    assert vector.is_real_embedding
    assert vector.degraded_reasons == ()

    assert fake.calls == [["一只猫", "一只狗"]]
    assert np.allclose(vector.vectors[0], np.array([3, 1, 0, 1]) / np.linalg.norm([3, 1, 0, 1]), atol=1e-6)



def test_unexpected_real_embedding_shape_degrades_loudly(monkeypatch):
    bad = FakeSentenceModel()
    bad.encode = lambda texts, **kwargs: np.zeros((len(texts), 3), dtype=np.float32)
    monkeypatch.setenv("AUGMENTOR_SEMANTIC_BACKEND", "sentence-transformers")
    monkeypatch.setattr("augmentor.semantic.load_sentence_model", lambda: bad)
    vector, mode = embed_texts_with_mode(["测试"], dimension=4)
    assert mode == "sentence-transformers"
    assert not vector.is_real_embedding
    assert isinstance(vector.degraded_reasons, tuple)
    assert any("dimension" in r for r in vector.degraded_reasons)


def test_invalid_backend_name_fails_loud(monkeypatch):
    monkeypatch.setenv("AUGMENTOR_SEMANTIC_BACKEND", "not-a-real-backend")
    with pytest.raises(DataValidationError, match="AUGMENTOR_SEMANTIC_BACKEND"):
        embed_texts_with_mode(["测试"], dimension=4)


def test_semantic_mode_returns_requested_mode(monkeypatch):
    assert semantic_mode() == "hash_fallback"
    monkeypatch.setenv("AUGMENTOR_SEMANTIC_BACKEND", "sentence-transformers")
    monkeypatch.setattr("augmentor.semantic.load_sentence_model", lambda: FakeSentenceModel())
    assert semantic_mode() == "sentence-transformers"


def test_model_load_oserror_degrades_to_hash(monkeypatch):
    """离线/无缓存时真实模型加载抛 OSError 也要显式降级，不把接口打成 500"""
    monkeypatch.setenv("AUGMENTOR_SEMANTIC_BACKEND", "sentence-transformers")

    def _boom():
        raise OSError("offline")

    monkeypatch.setattr("augmentor.semantic.load_sentence_model", _boom)
    vector, mode = embed_texts_with_mode(["一只猫"], dimension=4)
    assert mode == "sentence-transformers"
    assert not vector.is_real_embedding
    assert set(vector.degraded_reasons) == {"model_unavailable"}


def test_load_sentence_model_defaults_to_local_files_only(monkeypatch):
    """真实模型加载默认只读本地缓存，不联网触发 HuggingFace 重试"""
    import sys
    from types import ModuleType

    calls = {}

    class _FakeST:
        def __init__(self, name, **kwargs):
            calls["name"] = name
            calls["kwargs"] = kwargs

    fake_st = ModuleType("sentence_transformers")
    fake_st.SentenceTransformer = _FakeST
    monkeypatch.setitem(sys.modules, "sentence_transformers", fake_st)
    monkeypatch.delenv("AUGMENTOR_ALLOW_MODEL_DOWNLOAD", raising=False)

    from augmentor.semantic import load_sentence_model

    load_sentence_model()
    assert calls["kwargs"]["local_files_only"] is True
