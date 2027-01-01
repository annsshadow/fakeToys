# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""模型适配器的错误路径（t40：P5/P6 遗留风险）。

五只后端的「成功路径」在既有测试里已经钉住；这里补的是**上游出错时**的行为，
因为那才是用户真正会撞上的分支：HTTP 错误码、响应体缺字段、重试、异步路径。

全部用假会话/假 httpx 客户端驱动，不发真实请求，也不修改被测实现来「配合」断言。
"""

import asyncio
import types
from typing import ClassVar

import pytest

from augmentor.config import ModelConfig
from augmentor.exceptions import ModelGenerateError
from augmentor.models import (
    ClaudeBackend,
    ERNIEBackend,
    GeminiBackend,
    OllamaBackend,
    OpenAIBackend,
)


class _StatusError(Exception):
    """带 status_code 的 HTTP 错误替身（形状同 requests.HTTPError）"""

    def __init__(self, status: int):
        super().__init__(f"HTTP {status}")
        self.response = types.SimpleNamespace(status_code=status)


class _Response:
    def __init__(self, payload, status_code=200):
        self._payload = payload
        self.status_code = status_code

    def json(self):
        return self._payload

    def raise_for_status(self):
        if self.status_code >= 400:
            raise _StatusError(self.status_code)


class _Session:
    """同步会话替身：按顺序返回给定响应，并记录每次 post 的入参"""

    def __init__(self, responses):
        self.responses = list(responses)
        self.calls = []

    def post(self, url, **kwargs):
        self.calls.append({"url": url, "kwargs": kwargs})
        item = self.responses.pop(0)
        if isinstance(item, BaseException):
            raise item
        return item

    def close(self):
        pass


def _attach(backend, responses):
    session = _Session(responses)
    backend._session = session
    return session


def _ollama():
    return OllamaBackend(
        ModelConfig(type="ollama", base_url="http://localhost:11434", model="qwen")
    )


def _openai():
    return OpenAIBackend(ModelConfig(type="openai", api_key="k", model="gpt"))


def _claude():
    return ClaudeBackend(ModelConfig(type="claude", api_key="k", model="m"))


def _gemini():
    return GeminiBackend(ModelConfig(type="gemini", api_key="k", model="m"))


def _ernie():
    return ERNIEBackend(
        ModelConfig(type="baidu", api_key="ak", secret_key="sk", model="ernie")
    )


def _token_ok():
    return _Response({"access_token": "token-1", "expires_in": 3600})


def _generate_error(backend, prompt="问题"):
    """跑一次不重试的 generate，返回抛出的 ModelGenerateError"""
    with pytest.raises(ModelGenerateError) as caught:
        backend.generate(prompt, max_retries=0)
    return caught.value


#: 五只后端 + 让首个请求能走到推理那一步所需的预备响应（ERNIE 先换 token）
BACKENDS = [
    (_ollama, []),
    (_openai, []),
    (_claude, []),
    (_gemini, []),
    (_ernie, [_token_ok()]),
]


class TestHttpErrorsAreNotSwallowed:
    """HTTP 4xx/5xx 必须变成 ModelGenerateError，并保留状态码信息"""

    def test_4xx_becomes_model_generate_error(self):
        """401 这类「请求本身有问题」的错误不该被静默吞掉或返回空串"""
        for make_backend, extra in BACKENDS:
            backend = make_backend()
            _attach(backend, extra + [_Response({"error": "unauthorized"}, status_code=401)])

            err = _generate_error(backend)

            assert "401" in str(err), (
                f"{type(backend).__name__}: 错误信息里应保留上游状态码，实际: {err}"
            )

    def test_5xx_is_retried_then_reported(self):
        """5xx 可重试：给两次失败 + max_retries=2 时应真的打了两次，最终仍报错"""
        for make_backend, extra in BACKENDS:
            backend = make_backend()
            session = _attach(
                backend,
                extra + [
                    _Response({"error": "boom"}, status_code=503),
                    _Response({"error": "boom"}, status_code=503),
                ],
            )

            err = _generate_error_after(backend, attempts=2)

            assert "503" in str(err)
            api_calls = [c for c in session.calls if "oauth" not in c["url"]]
            assert len(api_calls) == 2, (
                f"{type(backend).__name__}: 503 属可重试错误，max_retries=2 就该调用两次"
            )


def _generate_error_after(backend, attempts):
    with pytest.raises(ModelGenerateError) as caught:
        backend.generate("问题", max_retries=attempts, retry_delay=0)
    return caught.value


class TestMalformedBodies:
    """响应体形状不对时必须报错，而不是返回空串让下游静默处理"""

    def test_openai_empty_choices_list(self):
        backend = _openai()
        _attach(backend, [_Response({"choices": []})])

        assert "API 响应异常" in str(_generate_error(backend))

    def test_ollama_message_without_content(self):
        backend = _ollama()
        _attach(backend, [_Response({"message": {}})])

        err = _generate_error(backend)
        assert "'content'" in str(err), (
            "message 存在但缺 content 时，当前由 KeyError 包成 ModelGenerateError"
        )

    def test_claude_content_without_text_block(self):
        backend = _claude()
        _attach(backend, [_Response({"content": [{"type": "tool_use", "id": "x"}]})])

        with pytest.raises(ModelGenerateError) as caught:
            backend.generate("问题", max_retries=0)
        assert "模型响应正文为空" in str(caught.value)
        assert "stop_reason=None" in str(caught.value), (
            "只有非文本块时应报正文为空并带 stop_reason，而不是返回空串或伪造文本"
        )

    def test_gemini_candidate_without_parts(self):
        backend = _gemini()
        _attach(backend, [_Response({"candidates": [{"content": {}}]})])

        with pytest.raises(ModelGenerateError) as caught:
            backend.generate("问题", max_retries=0)
        assert "模型响应正文为空" in str(caught.value)
        assert "finishReason=None" in str(caught.value)

    def test_ernie_token_without_access_token(self):
        backend = _ernie()
        _attach(backend, [_Response({"error": "invalid credentials"})])

        err = _generate_error(backend)

        assert "获取访问令牌失败" in str(err)
        assert "invalid credentials" in str(err), "上游的失败原因应保留在错误里便于排查"

    def test_ernie_truncated_chat_response(self):
        backend = _ernie()
        _attach(backend, [_token_ok(), _Response({"result": "半截", "is_truncated": True})])

        assert "响应被截断" in str(_generate_error(backend))


class TestOpenAIParseResponseGuards:
    """_parse_response 只校验 choices，缺 message/content 时由 KeyError 兜成 ModelGenerateError"""

    def test_choice_without_message(self):
        backend = _openai()
        _attach(backend, [_Response({"choices": [{}]})])

        assert "'message'" in str(_generate_error(backend))

    def test_message_without_content(self):
        backend = _openai()
        _attach(backend, [_Response({"choices": [{"message": {}}]})])

        assert "'content'" in str(_generate_error(backend))


class _FakeAsyncResponse:
    def __init__(self, payload, status_code=200):
        self._payload = payload
        self.status_code = status_code

    def json(self):
        return self._payload

    def raise_for_status(self):
        if self.status_code >= 400:
            raise _StatusError(self.status_code)


class _FakeAsyncClient:
    instances: ClassVar[list] = []

    def __init__(self, timeout=None):
        self.timeout = timeout
        self.posts = []
        self.closed = False
        _FakeAsyncClient.instances.append(self)

    async def post(self, url, json=None, headers=None, params=None, timeout=None):
        self.posts.append(
            {"url": url, "json": json, "headers": headers, "params": params,
             "timeout": timeout}
        )
        if "oauth" in url:
            return _FakeAsyncResponse({"access_token": "t", "expires_in": 3600})
        if "access_token=" in url:
            return _FakeAsyncResponse({"result": "ok"})
        if "messages" in url:
            return _FakeAsyncResponse({"content": [{"type": "text", "text": "ok"}]})
        if "generateContent" in url:
            return _FakeAsyncResponse({"candidates": [{"content": {"parts": [{"text": "ok"}]}}]})
        if "chat/completions" in url:
            return _FakeAsyncResponse({"choices": [{"message": {"content": "ok"}}]})
        return _FakeAsyncResponse({"message": {"content": "ok"}})

    async def aclose(self):
        self.closed = True


def test_async_http_error_becomes_model_generate_error(monkeypatch):
    """异步路径同样不能吞 HTTP 错误（原生 httpx 分支）"""
    import httpx

    class _Failing(_FakeAsyncClient):
        async def post(self, url, json=None, headers=None, params=None, timeout=None):
            self.posts.append({"url": url})
            return _FakeAsyncResponse({"error": "bad"}, status_code=400)

    monkeypatch.setattr(httpx, "AsyncClient", _Failing)

    for make_backend in (_ollama, _openai, _claude, _gemini, _ernie):
        backend = make_backend()
        _FakeAsyncClient.instances.clear()
        with pytest.raises(ModelGenerateError) as caught:
            asyncio.run(backend.agenerate("hi", max_retries=0))
        assert "400" in str(caught.value), type(backend).__name__


def test_async_client_is_rebuilt_after_loop_switch(monkeypatch):
    """换事件循环后旧客户端必须关闭并重建，而不是跨循环复用"""
    import httpx

    _FakeAsyncClient.instances.clear()
    monkeypatch.setattr(httpx, "AsyncClient", _FakeAsyncClient)
    backend = _openai()

    async def first():
        await backend.agenerate("a", max_retries=0)
        return backend._async_client

    first_client = asyncio.run(first())
    asyncio.run(backend.agenerate("b", max_retries=0))

    assert first_client.closed, "换循环时旧 AsyncClient 必须被关闭"
    assert backend._async_client is not first_client


def _close_twice(backend):
    async def run():
        await backend.agenerate("x", max_retries=0)
        await backend.aclose()
        await backend.aclose()

    asyncio.run(run())


def test_async_close_is_idempotent(monkeypatch):
    """aclose 两次都不该炸：第二次时客户端已经是 None（五只后端同一形状）"""
    import httpx

    monkeypatch.setattr(httpx, "AsyncClient", _FakeAsyncClient)

    for make_backend in (_ollama, _openai, _claude, _gemini, _ernie):
        backend = make_backend()
        _FakeAsyncClient.instances.clear()

        _close_twice(backend)
        assert _FakeAsyncClient.instances[0].closed, type(backend).__name__


def test_async_ollama_malformed_body(monkeypatch):
    """异步分支的「message 缺失」同样要报 ModelGenerateError，而不是 KeyError"""
    import httpx

    class _Bad(_FakeAsyncClient):
        async def post(self, url, json=None, headers=None, params=None, timeout=None):
            return _FakeAsyncResponse({"error": "no message"})

    monkeypatch.setattr(httpx, "AsyncClient", _Bad)

    with pytest.raises(ModelGenerateError) as caught:
        asyncio.run(_ollama().agenerate("hi", max_retries=0))

    assert "API 响应异常" in str(caught.value)


def test_async_ernie_token_failure_keeps_the_reason(monkeypatch):
    """异步换 token 失败时必须报出上游原文，并且不再发推理请求"""
    import httpx

    class _NoToken(_FakeAsyncClient):
        async def post(self, url, json=None, headers=None, params=None, timeout=None):
            if "oauth" in url:
                return _FakeAsyncResponse({"error": "invalid client_secret"})
            return await super().post(url, json=json, headers=headers,
                                      params=params, timeout=timeout)

    monkeypatch.setattr(httpx, "AsyncClient", _NoToken)

    with pytest.raises(ModelGenerateError) as caught:
        asyncio.run(_ernie().agenerate("hi", max_retries=0))

    assert "获取访问令牌失败" in str(caught.value)
    assert "invalid client_secret" in str(caught.value)


class TestAsyncTokenTimeoutIsNotTheInferenceKnob:
    """ERNIE 换 token 的超时口径：同步与异步都必须走 10 秒的鉴权档。

    A74 明确要求 token 换取单独拍（不动推理旋钮），ernie.py 的类注释也写着
    「推理请求的超时走 self._request_timeout」。同步 _get_access_token 传了
    timeout=TOKEN_REQUEST_TIMEOUT，异步 _aget_access_token 原先没传，
    于是落到 AsyncClient 的推理档（这里拨到 45 秒）→ 一次凭据错误要干等 45 秒。
    """

    def test_async_token_call_keeps_the_auth_timeout(self, monkeypatch):
        import httpx

        _FakeAsyncClient.instances.clear()
        monkeypatch.setattr(httpx, "AsyncClient", _FakeAsyncClient)
        backend = ERNIEBackend(
            ModelConfig(type="baidu", api_key="ak", secret_key="sk", model="ernie"),
            default_request_timeout=45.0,
        )

        asyncio.run(backend.agenerate("hi", max_retries=0))

        token_call = next(p for p in _FakeAsyncClient.instances[0].posts
                          if "oauth" in p["url"])
        assert token_call.get("timeout") == ERNIEBackend.TOKEN_REQUEST_TIMEOUT, (
            "换 token 不该跟推理旋钮走"
        )


class TestBaseAccountingExports:
    """base.py 的两个出口：累计耗时属性与 _cache_store 的缺省键分支"""

    def test_total_generate_seconds_is_exported_and_grows(self):
        backend = _openai()
        assert backend.total_generate_seconds == 0.0
        _attach(backend, [_Response({"choices": [{"message": {"content": "ok"}}]})])

        backend.generate("问题", max_retries=0)

        # 单次调用可能落在同一个时钟刻度里（elapsed 恰为 0.0），所以不断言 > 0，
        # 只断属性读到的就是那份累计值本身。
        assert backend.total_generate_seconds == backend._total_generate_seconds
        assert backend.total_generate_seconds >= 0.0

    def test_cache_store_computes_the_key_when_not_given_one(self):
        """_cache_store 的 cache_key 是可选参数：不给时要自己算并写进内存缓存"""
        backend = _openai()

        backend._cache_store("问题", "回答")

        assert backend._cache_get(backend._cache_key("问题")) == "回答"

def _use_twice(backend):
    async def twice():
        await backend.agenerate("a", max_retries=0)
        await backend.agenerate("b", max_retries=0)

    asyncio.run(twice())


def test_async_client_is_reused_within_one_loop(monkeypatch):
    """同一事件循环里连续两次调用必须复用同一个 AsyncClient（不重复建连）"""
    import httpx

    monkeypatch.setattr(httpx, "AsyncClient", _FakeAsyncClient)

    for make_backend in (_ollama, _openai, _claude, _gemini, _ernie):
        backend = make_backend()
        _FakeAsyncClient.instances.clear()

        _use_twice(backend)
        assert len(_FakeAsyncClient.instances) == 1, type(backend).__name__


def _run_with_uncloseable_client(backend):
    async def first():
        await backend.agenerate("a", max_retries=0)

        async def failing_close():
            raise RuntimeError("event loop is closed")

        backend._async_client.aclose = failing_close

    asyncio.run(first())
    asyncio.run(backend.agenerate("b", max_retries=0))


def test_async_client_close_failure_does_not_block_rebuild(monkeypatch):
    """旧客户端关不掉（循环已关）时只记 debug，仍要重建可用的客户端"""
    import httpx

    monkeypatch.setattr(httpx, "AsyncClient", _FakeAsyncClient)

    for make_backend in (_ollama, _openai, _claude, _gemini, _ernie):
        backend = make_backend()
        _FakeAsyncClient.instances.clear()

        _run_with_uncloseable_client(backend)

        assert backend._async_client is _FakeAsyncClient.instances[-1]
        assert not backend._async_client.closed, type(backend).__name__

def test_async_token_refresh_is_serialized_across_concurrent_calls(monkeypatch):
    """并发两路只换一次 token：第二路在锁内复查时命中，不再打鉴权端点"""
    import httpx

    class _SlowToken(_FakeAsyncClient):
        async def post(self, url, json=None, headers=None, params=None, timeout=None):
            if "oauth" in url:
                await asyncio.sleep(0.01)
            return await super().post(url, json=json, headers=headers,
                                      params=params, timeout=timeout)

    monkeypatch.setattr(httpx, "AsyncClient", _SlowToken)
    backend = _ernie()
    _FakeAsyncClient.instances.clear()

    async def both():
        return await asyncio.gather(
            backend.agenerate("a", max_retries=0),
            backend.agenerate("b", max_retries=0),
        )

    assert asyncio.run(both()) == ["ok", "ok"]
    token_calls = [
        call for client in _FakeAsyncClient.instances
        for call in client.posts if "oauth" in call["url"]
    ]
    assert len(token_calls) == 1, "并发调用不该各自换一次 token"