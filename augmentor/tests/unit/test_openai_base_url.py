# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""OpenAI 后端可配置 base_url：指向 LM Studio 等 OpenAI 兼容端点。

改前 API_URL 写死成官方地址，本地兼容服务无法对接；Claude/Gemini/Ollama
三个后端早已有 config.base_url，OpenAI 是唯一漏的那个。本轮补齐同一惯例：
- 未配置 base_url → 官方地址逐字节不变（既有调用方与磁盘缓存不失效）
- 配置 base_url → 去尾斜杠后拼 /chat/completions
- 同步与异步两条路径走同一个 api_url（避免"切异步端点变了"）
- api_key 仍必填（本地服务填占位串即可），不放宽 fail-loud 契约
"""
import asyncio
import sys
from pathlib import Path

import pytest

AI_DIR = Path(__file__).resolve().parents[2]
if str(AI_DIR) not in sys.path:
    sys.path.insert(0, str(AI_DIR))

from augmentor.config import ModelConfig  # noqa: E402
from augmentor.exceptions import ModelNotConfiguredError  # noqa: E402
from augmentor.models.openai_model import OpenAIBackend  # noqa: E402

LOCAL = "http://127.0.0.1:1234/v1"
LOCAL_URL = f"{LOCAL}/chat/completions"
OFFICIAL_URL = "https://api.openai.com/v1/chat/completions"


def _backend(base_url=None, model="m"):
    return OpenAIBackend(ModelConfig(type="openai", api_key="k", model=model,
                                     base_url=base_url))


class _Resp:
    status_code = 200

    def json(self):
        return {"choices": [{"message": {"content": "ok"}}]}

    def raise_for_status(self):
        pass


class _SyncSession:
    def __init__(self):
        self.calls = []

    def post(self, url, **kwargs):
        self.calls.append({"url": url, "kwargs": kwargs})
        return _Resp()

    def close(self):
        pass


class _AsyncResp:
    status_code = 200

    def raise_for_status(self):
        pass

    def json(self):
        return {"choices": [{"message": {"content": "ok"}}]}


class _FakeAsyncClient:
    instances = []

    def __init__(self, timeout=None):
        self.posts = []
        self.closed = False
        _FakeAsyncClient.instances.append(self)

    async def post(self, url, **kwargs):
        self.posts.append({"url": url, "json": kwargs.get("json"),
                           "headers": kwargs.get("headers")})
        return _AsyncResp()

    async def aclose(self):
        self.closed = True


class TestDefaultBaseUrlUnchanged:
    """未配置 base_url：官方地址逐字节不变，既有调用方与缓存不受影响"""

    def test_default_api_url_is_official(self):
        assert _backend().api_url == OFFICIAL_URL
        assert OpenAIBackend.API_URL == OFFICIAL_URL

    def test_api_url_matches_class_constant_by_default(self):
        assert _backend().api_url == OpenAIBackend.API_URL

    def test_default_sync_request_uses_official_url(self):
        backend = _backend()
        session = _SyncSession()
        backend._get_session = lambda: session
        backend.generate("p", max_retries=0)
        assert session.calls[0]["url"] == OFFICIAL_URL


class TestCustomBaseUrl:
    def test_custom_base_url_is_used(self):
        assert _backend(LOCAL).api_url == LOCAL_URL

    def test_trailing_slash_is_stripped(self):
        assert _backend(LOCAL + "/").api_url == LOCAL_URL

    def test_custom_sync_request_uses_local_url(self):
        backend = _backend(LOCAL)
        session = _SyncSession()
        backend._get_session = lambda: session
        backend.generate("p", max_retries=0)
        assert session.calls[0]["url"] == LOCAL_URL

    def test_custom_async_request_uses_local_url(self, monkeypatch):
        import httpx
        _FakeAsyncClient.instances.clear()
        monkeypatch.setattr(httpx, "AsyncClient", _FakeAsyncClient)

        backend = _backend(LOCAL)
        asyncio.run(backend.agenerate("p", max_retries=0))

        sent = _FakeAsyncClient.instances[0].posts[0]
        assert sent["url"] == LOCAL_URL
        assert sent["headers"]["Authorization"] == "Bearer k"
        assert sent["json"]["model"] == "m"

    def test_sync_and_async_paths_share_the_same_url(self, monkeypatch):
        """两条路径必须同址：否则"切异步后端点变了"只能靠肉眼比对发现。"""
        import httpx
        _FakeAsyncClient.instances.clear()
        monkeypatch.setattr(httpx, "AsyncClient", _FakeAsyncClient)

        backend = _backend(LOCAL)
        session = _SyncSession()
        backend._get_session = lambda: session
        # 用不同 prompt：同一 prompt 第二次会被内存缓存命中、不再发 HTTP，
        # 那样就测不到异步路径的地址（这个用例的意图正是比两条路径同址）。
        backend.generate("p-sync", max_retries=0)
        asyncio.run(backend.agenerate("p-async", max_retries=0))

        assert session.calls[0]["url"] == _FakeAsyncClient.instances[0].posts[0]["url"]


class TestContractsKept:
    def test_api_key_still_required_with_base_url(self):
        """本地端点也要 api_key（填占位串即可），不放宽 fail-loud 契约。"""
        with pytest.raises(ModelNotConfiguredError):
            OpenAIBackend(ModelConfig(type="openai", model="m", base_url=LOCAL))

    def test_cache_key_does_not_include_base_url(self):
        """缓存键口径不随本轮改动：本地/官方同名模型仍共用缓存（既有约定）。

        钉住它是为了避免未来误把 base_url 塞进键、让既有磁盘缓存整体失效；
        真正的"端点切换后清缓存"由部署方按既有配置变更流程处理，不在本轮范围。
        """
        assert _backend()._cache_key("p") == _backend(LOCAL)._cache_key("p")
