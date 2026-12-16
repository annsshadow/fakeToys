# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""C19：token / 费用账本

三条判据：① 每次 AI 调用都记账（含失败调用）；② 账本读数带「估算」标记、费率
未配置时计 0 而不臆造价格；③ 路由能取到「本次调用的差量」，不让跨请求累计
混进单次回执。
"""

import pytest


class TestEstimateTokens:
    def test_empty_or_non_text_is_zero(self):
        from api.token_ledger import estimate_tokens

        assert estimate_tokens("") == 0
        assert estimate_tokens(None) == 0

    def test_cjk_counts_per_character(self):
        from api.token_ledger import estimate_tokens

        assert estimate_tokens("中文测试") == 4

    def test_latin_groups_four_characters(self):
        from api.token_ledger import estimate_tokens

        assert estimate_tokens("abcd") == 1
        assert estimate_tokens("abcde") == 2

    def test_whitespace_and_mixed(self):
        from api.token_ledger import estimate_tokens

        # 中文 2 + 英文 4 字符 → 1，空白不计数
        assert estimate_tokens("中文 a b c d") == 3


class TestTokenLedger:
    def test_record_accumulates_with_estimate_flag(self):
        from api.token_ledger import TokenLedger

        ledger = TokenLedger()
        ledger.record(operation="translate", model="stub",
                      prompt_tokens=4, completion_tokens=2)
        ledger.record(operation="translate", model="stub",
                      prompt_tokens=1, completion_tokens=3)
        snap = ledger.snapshot()
        assert snap["calls"] == 2
        assert snap["prompt_tokens"] == 5
        assert snap["completion_tokens"] == 5
        assert snap["total_tokens"] == 10
        assert snap["estimated"] is True

    def test_rate_defaults_to_zero_and_is_never_negative(self, monkeypatch):
        from api.token_ledger import TokenLedger

        monkeypatch.delenv("AUGMENTOR_TOKEN_COST_PER_1K_USD", raising=False)
        assert TokenLedger._rate() == 0.0
        monkeypatch.setenv("AUGMENTOR_TOKEN_COST_PER_1K_USD", "-3")
        assert TokenLedger._rate() == 0.0

    def test_bad_rate_string_falls_back_to_zero(self, monkeypatch):
        from api.token_ledger import TokenLedger

        monkeypatch.setenv("AUGMENTOR_TOKEN_COST_PER_1K_USD", "not-a-number")
        assert TokenLedger._rate() == 0.0

    def test_cost_scales_with_configured_rate(self, monkeypatch):
        from api.token_ledger import TokenLedger

        monkeypatch.setenv("AUGMENTOR_TOKEN_COST_PER_1K_USD", "1")
        assert TokenLedger._rate() == 1.0
        ledger = TokenLedger()
        ledger.record(operation="translate", model="stub",
                      prompt_tokens=500, completion_tokens=500)
        # 费率 1 美元/1K → 1000 tokens 计 1 美元
        assert ledger.snapshot()["estimated_cost_usd"] == 1.0

    def test_concurrent_record_does_not_lose_updates(self):
        """账本是进程级单例：翻译端点并发时，三处 `+=` 必须不丢更新。

        GIL 只在字节码边界切换，`self.x += 1` 是「读-加-写」三步，
        把切换间隔压到最小后几乎必然交错；没有锁时这个断言会稳定失败。
        """

        import sys
        import threading

        from api.token_ledger import TokenLedger

        ledger = TokenLedger()
        threads, per_thread = 8, 20000

        def worker() -> None:
            for _ in range(per_thread):
                ledger.record(operation="translate", model="stub",
                              prompt_tokens=10, completion_tokens=5)

        old = sys.getswitchinterval()
        sys.setswitchinterval(1e-6)
        try:
            pool = [threading.Thread(target=worker) for _ in range(threads)]
            for t in pool:
                t.start()
            for t in pool:
                t.join()
            snap = ledger.snapshot()
        finally:
            sys.setswitchinterval(old)

        want = threads * per_thread
        assert snap["calls"] == want
        assert snap["prompt_tokens"] == want * 10
        assert snap["completion_tokens"] == want * 5


class TestDelta:
    def test_delta_is_only_this_calls_usage(self):
        from api.token_ledger import delta

        before = {"calls": 2, "prompt_tokens": 10, "completion_tokens": 5,
                  "total_tokens": 15, "estimated": True, "estimated_cost_usd": 0.01}
        after = {"calls": 3, "prompt_tokens": 14, "completion_tokens": 9,
                 "total_tokens": 23, "estimated": True, "estimated_cost_usd": 0.02}
        out = delta(before, after)
        assert out == {"calls": 1, "prompt_tokens": 4, "completion_tokens": 4,
                       "total_tokens": 8, "estimated": True,
                       "estimated_cost_usd": 0.01}


class TestMeteredBackend:
    def test_none_backend_is_not_wrapped(self):
        from api.token_ledger import TokenLedger, metered_backend

        assert metered_backend(None, TokenLedger()) is None

    def test_each_successful_generate_is_recorded(self):
        from api.token_ledger import TokenLedger, metered_backend

        class Stub:
            def generate(self, prompt):
                return "答案译文"

        ledger = TokenLedger()
        metered = metered_backend(Stub(), ledger, model_name="stub")
        assert metered.generate("问题一") == "答案译文"
        snap = ledger.snapshot()
        assert snap["calls"] == 1
        assert snap["prompt_tokens"] > 0
        assert snap["completion_tokens"] > 0

    def test_failed_generate_is_recorded_then_reraised(self):
        from api.token_ledger import TokenLedger, metered_backend

        class Stub:
            def generate(self, prompt):
                raise RuntimeError("backend down")

        ledger = TokenLedger()
        metered = metered_backend(Stub(), ledger, model_name="stub")
        with pytest.raises(RuntimeError, match="backend down"):
            metered.generate("问题")
        snap = ledger.snapshot()
        assert snap["calls"] == 1
        assert snap["completion_tokens"] == 0

    def test_kwargs_are_forwarded_and_attributes_proxied(self):
        from api.token_ledger import TokenLedger, metered_backend

        class Stub:
            retry_count = 3

            def generate(self, prompt, max_retries=0):
                return f"{prompt}:{max_retries}"

        metered = metered_backend(Stub(), TokenLedger(), model_name="stub")
        assert metered.retry_count == 3
        assert metered.generate("p", max_retries=2) == "p:2"

    def test_each_successful_agenerate_is_recorded(self):
        from api.token_ledger import TokenLedger, metered_backend
        import asyncio

        class Stub:
            async def agenerate(self, prompt):
                return "异步答案"

        ledger = TokenLedger()
        metered = metered_backend(Stub(), ledger, model_name="stub")
        assert asyncio.run(metered.agenerate("异步问题")) == "异步答案"
        snap = ledger.snapshot()
        assert snap["calls"] == 1
        assert snap["prompt_tokens"] > 0
        assert snap["completion_tokens"] > 0

    def test_failed_agenerate_is_recorded_then_reraised(self):
        from api.token_ledger import TokenLedger, metered_backend
        import asyncio

        class Stub:
            async def agenerate(self, prompt):
                raise RuntimeError("async backend down")

        ledger = TokenLedger()
        metered = metered_backend(Stub(), ledger, model_name="stub")
        with pytest.raises(RuntimeError, match="async backend down"):
            asyncio.run(metered.agenerate("异步问题"))
        snap = ledger.snapshot()
        assert snap["calls"] == 1
        assert snap["completion_tokens"] == 0
