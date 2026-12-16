# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""C19 — token / 费用账本（估算口径，显式标记，不臆造价格）。

不新增 REST 端点；路由层在现有翻译回执里回读快照。
"""

from __future__ import annotations

import os
import threading
import unicodedata
from typing import Any, Dict, Optional


_RATE_ENV = "AUGMENTOR_TOKEN_COST_PER_1K_USD"


def estimate_tokens(text: Any) -> int:
    """粗略估算 token 数：中日韩逐字符，其余每 4 字符 1 token；空白不计。

    这是近似值而非模型分词器输出，故账本统一标记 estimated=True。
    """

    if not isinstance(text, str) or not text:
        return 0
    total = 0
    latin = 0
    for ch in text:
        if ch.isspace():
            continue
        if unicodedata.east_asian_width(ch) in ("W", "F"):
            if latin:
                total += (latin + 3) // 4
                latin = 0
            total += 1
        else:
            latin += 1
    if latin:
        total += (latin + 3) // 4
    return total


def _rate() -> float:
    """每 1K token 美元价；未配置 / 非法 / 负值一律 0，绝不臆造费率。"""

    raw = os.environ.get(_RATE_ENV, "")
    try:
        value = float(raw)
    except (TypeError, ValueError):
        return 0.0
    if value <= 0 or value != value or value in (float("inf"), float("-inf")):
        return 0.0
    return value


class TokenLedger:
    """进程级累加账本：每次 AI 调用（成功或失败）都留痕。"""

    def __init__(self) -> None:
        # 账本是进程级单例，翻译端点会被多个请求线程同时调用；三处 `+=`
        # 没有同步时既会丢更新，也会让快照差把别人的 token 算进本次回执。
        self._lock = threading.Lock()
        self.calls = 0
        self.prompt_tokens = 0
        self.completion_tokens = 0

    _rate = staticmethod(_rate)

    def record(self, *, operation: str, model: str,
               prompt_tokens: int = 0, completion_tokens: int = 0) -> None:
        with self._lock:
            self.calls += 1
            self.prompt_tokens += max(0, int(prompt_tokens or 0))
            self.completion_tokens += max(0, int(completion_tokens or 0))

    def snapshot(self) -> Dict[str, Any]:
        with self._lock:
            calls, prompt, completion = (
                self.calls, self.prompt_tokens, self.completion_tokens)
        total = prompt + completion
        return {
            "calls": calls,
            "prompt_tokens": prompt,
            "completion_tokens": completion,
            "total_tokens": total,
            "estimated": True,
            "estimated_cost_usd": round(total * _rate() / 1000.0, 6),
        }


def delta(before: Dict[str, Any], after: Dict[str, Any]) -> Dict[str, Any]:
    """两次快照之差，用于单次 HTTP 回执；estimated 取后一次口径。"""

    def diff(key: str) -> int:
        return max(0, int(after.get(key, 0)) - int(before.get(key, 0)))

    def cost_diff() -> float:
        raw = float(after.get("estimated_cost_usd", 0.0)) - float(
            before.get("estimated_cost_usd", 0.0)
        )
        return round(max(0.0, raw), 6)

    return {
        "calls": diff("calls"),
        "prompt_tokens": diff("prompt_tokens"),
        "completion_tokens": diff("completion_tokens"),
        "total_tokens": diff("total_tokens"),
        "estimated": bool(after.get("estimated", True)),
        "estimated_cost_usd": cost_diff(),
    }


class _MeteredBackend:
    """代理后端：把 generate / agenerate 的 token 用量写入账本，再原样抛错。"""

    def __init__(self, backend: Any, ledger: TokenLedger, model_name: str) -> None:
        object.__setattr__(self, "_backend", backend)
        object.__setattr__(self, "_ledger", ledger)
        object.__setattr__(self, "_model_name", model_name)

    def _record(self, prompt: str, result: Any = None, *, failed: bool = False) -> None:
        completion_tokens = 0 if failed else estimate_tokens(
            result if isinstance(result, str) else getattr(result, "content", "")
        )
        self._ledger.record(
            operation="generate", model=self._model_name,
            prompt_tokens=estimate_tokens(prompt),
            completion_tokens=completion_tokens,
        )

    def generate(self, prompt: str, *args: Any, **kwargs: Any) -> Any:
        try:
            result = self._backend.generate(prompt, *args, **kwargs)
        except Exception:
            self._record(prompt, failed=True)
            raise
        self._record(prompt, result)
        return result

    async def agenerate(self, prompt: str, *args: Any, **kwargs: Any) -> Any:
        """异步版必须同样入账：漏掉它，异步端点的用量在账本里就是 0。"""
        try:
            result = await self._backend.agenerate(prompt, *args, **kwargs)
        except Exception:
            self._record(prompt, failed=True)
            raise
        self._record(prompt, result)
        return result

    def __getattr__(self, name: str) -> Any:
        return getattr(self._backend, name)


def metered_backend(backend: Any, ledger: TokenLedger, *,
                    model_name: Optional[str] = None) -> Any:
    """用账本代理任意模型后端；不改后端基类（保持写范围在 api/）。

    `backend is None` 必须原样透传：缺失后端的 SDK 判据是 `ModelNotConfiguredError`（→ 400），
    代理会把 AttributeError 吞成「逐条失败但 200」，所以这里不包 None。
    """

    if backend is None:
        return None
    return _MeteredBackend(backend, ledger, model_name or type(backend).__name__)


_ledger = TokenLedger()


def get_ledger() -> TokenLedger:
    return _ledger


def snapshot() -> Dict[str, Any]:
    return _ledger.snapshot()
