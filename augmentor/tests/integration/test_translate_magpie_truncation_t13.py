# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t13：批量翻译 / OpenAI 兼容端点的截断与空译文语义

推理型 OpenAI 兼容端点（Magpie group/safe-free）会把 max_tokens 全耗在
reasoning_content 上，HTTP 仍是 200，但 message.content 为 null。旧实现原样
返回 None，翻译层随后 `None.strip()` 抛 AttributeError；空串则被当成「翻译成功」
把原文抹掉。这两条路径都必须出声、不可重试，且回执如实报告哪几条没翻成。
"""

import pytest

from augmentor.config import ModelConfig
from augmentor.exceptions import ModelGenerateError, ModelResponseError
from augmentor.language import translate_dataset
from augmentor.models.openai_model import OpenAIBackend
from augmentor.retry import classify_error


class _FakeResponse:
    def __init__(self, payload):
        self._payload = payload

    def raise_for_status(self):
        return None

    def json(self):
        return self._payload


class _FakeSession:
    def __init__(self, payloads):
        self.payloads = list(payloads)
        self.calls = 0

    def post(self, url, json=None, headers=None, timeout=None):
        self.calls += 1
        return _FakeResponse(self.payloads[min(self.calls - 1, len(self.payloads) - 1)])


def _truncated_payload(content=None, reasoning="推理过程占了全部额度"):
    return {
        "choices": [{
            "message": {"reasoning_content": reasoning, "content": content},
            "finish_reason": "length",
        }],
        "usage": {
            "completion_tokens": 16,
            "completion_tokens_details": {"reasoning_tokens": 16},
        },
    }


def _backend_with_payloads(monkeypatch, payloads, model="group/safe-free"):
    backend = OpenAIBackend(ModelConfig(type="openai", api_key="k", model=model))
    session = _FakeSession(payloads)
    monkeypatch.setattr(backend, "_get_session", lambda: session)
    return backend, session


class TestOpenAIResponseGuard:

    def test_truncated_reasoning_only_response_is_non_retryable_and_actionable(self, monkeypatch):
        backend, session = _backend_with_payloads(monkeypatch, [_truncated_payload()])

        with pytest.raises(ModelGenerateError) as exc_info:
            backend.generate("把这句话翻译成英文", max_retries=3, retry_delay=0.0)

        message = str(exc_info.value)
        assert "共尝试 1 次" in message, "响应结构问题不应重复烧同样的额度"
        assert "finish_reason=length" in message
        assert "reasoning_tokens=16" in message
        assert "max_output_tokens" in message
        assert session.calls == 1
        assert backend.retry_count == 0

    def test_truncated_response_with_partial_content_is_still_rejected(self, monkeypatch):
        backend, _ = _backend_with_payloads(
            monkeypatch, [_truncated_payload(content="What does a cat like")]
        )

        with pytest.raises(ModelGenerateError, match="finish_reason=length"):
            backend.generate("翻译", max_retries=0)

    def test_blank_content_with_reasoning_is_rejected(self, monkeypatch):
        payload = {
            "choices": [{
                "message": {"reasoning_content": "只输出了推理", "content": "   "},
                "finish_reason": "stop",
            }]
        }
        backend, _ = _backend_with_payloads(monkeypatch, [payload])

        with pytest.raises(ModelGenerateError, match="reasoning_content"):
            backend.generate("翻译", max_retries=0)

    def test_parse_response_error_is_classified_non_retryable(self):
        assert classify_error(ModelResponseError("模型响应正文为空")) == (False, None)


class TestTranslateReceiptTruthfulness:

    def test_empty_model_output_fails_and_keeps_source_text(self):
        class BlankBackend:
            def __init__(self):
                self.calls = 0

            def generate(self, prompt):
                self.calls += 1
                return "   "

        backend = BlankBackend()
        result = translate_dataset(
            [{"instruction": "猫喜欢吃什么食物"}],
            backend=backend,
            supported_langs=["zh", "en"],
            default_target_lang="en",
            batch_size=10,
        )

        assert backend.calls == 1
        assert result["failed"] == 1
        assert result["failed_indices"] == [0]
        assert result["skipped"] == 0
        assert "模型返回空译文" in result["errors"][0]["error"]
        assert result["items"][0] == {"instruction": "猫喜欢吃什么食物"}

    def test_none_model_output_fails_without_attribute_error(self):
        class NoneBackend:
            def generate(self, prompt):
                return None

        result = translate_dataset(
            [{"instruction": "猫喜欢吃什么食物"}],
            backend=NoneBackend(),
            supported_langs=["zh", "en"],
            default_target_lang="en",
            batch_size=10,
        )

        assert result["failed"] == 1
        err = result["errors"][0]["error"]
        assert err.startswith("ModelResponseError: 模型返回空译文")
        assert "目标语言 en" in err
        assert result["items"][0]["instruction"] == "猫喜欢吃什么食物"

    def test_blank_and_same_language_items_are_reported_as_skipped(self):
        class CountingBackend:
            def __init__(self):
                self.calls = 0

            def generate(self, prompt):
                self.calls += 1
                return "What does a cat like to eat?"

        items = [
            {"instruction": ""},
            {"instruction": "   "},
            {"instruction": "Hello world"},
            {"instruction": "猫喜欢吃什么食物"},
        ]
        backend = CountingBackend()
        result = translate_dataset(
            items,
            backend=backend,
            supported_langs=["zh", "en"],
            default_target_lang="en",
            batch_size=10,
        )

        assert backend.calls == 1
        assert result["failed"] == 0
        assert result["skipped"] == 3
        assert result["skipped_indices"] == [0, 1, 2]
        assert result["total"] - result["failed"] - result["skipped"] == 1
        assert result["items"][0] == {"instruction": ""}, "空白条目不得被抹成空译文或盖语言戳"
        assert result["items"][1] == {"instruction": "   "}
        assert result["items"][2]["language"] == "en"
        assert result["items"][3]["instruction"] == "What does a cat like to eat?"
        assert result["items"][3]["instruction_original"] == "猫喜欢吃什么食物"
