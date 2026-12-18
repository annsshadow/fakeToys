# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""Prometheus 文本指标出口（GET /metrics）。

口径（对齐 laiyipao 的 /metrics 思路，只暴露本服务真实可得的进程内计数）：

- **进程内计数**：每个 uvicorn worker 各有一份计数器，Prometheus 会看到多实例
  序列；要总量时按实例聚合。这里**不加** worker / 主机 / 请求路径等 label：
  它们要么是部署信息、要么是高基数来源（见测试里的 AST 守卫）。
- **无 label**：全部指标都是固定名字的标量，序列数 = 指标条数（有上限断言）。
- **开关**：`METRICS_ENABLED=false`（0/no/off 同义）时端点返回 404：明确「未提供」
  比返回 200 空体更不容易被误读成「指标全 0」。
"""

from __future__ import annotations

import os

from fastapi import APIRouter, HTTPException
from fastapi.responses import PlainTextResponse

from ..deps import get_pipeline

router = APIRouter(tags=["status"])

METRICS_ENABLED_ENV = "METRICS_ENABLED"
_FALSY = {"0", "false", "no", "off"}

# 序列数上限：全部指标都没有 label，当前 7 条；OTel 每个 stream 默认上限 2000，
# 这里取更小的 64（仍有 9 倍余量）。超了说明有人加了 label 或 per-request 序列。
MAX_SERIES = 64

CONTENT_TYPE = "text/plain; version=0.0.4"


def metrics_enabled() -> bool:
    """METRICS_ENABLED 默认开；只有明确的 falsy 值（0/false/no/off）才关闭。"""
    return os.environ.get(METRICS_ENABLED_ENV, "true").strip().lower() not in _FALSY


def _process_stats() -> dict[str, float]:
    """当前管道模型后端的进程内读数；不可用时返回空表（不编数）。"""
    try:
        pipeline = get_pipeline()
    except Exception:
        return {}
    backend = getattr(pipeline, "model_backend", None)
    if backend is None:
        return {}
    stats: dict[str, float] = {
        "retries": float(getattr(backend, "retry_count", 0) or 0),
        "generate_seconds": float(getattr(backend, "total_generate_seconds", 0.0) or 0.0),
    }
    cache = getattr(backend, "response_cache", None)
    if cache is not None:
        cache_stats = cache.stats
        stats.update(
            hits=float(cache_stats["hits"]),
            misses=float(cache_stats["misses"]),
            entries=float(cache_stats["entries"]),
            cache_bytes=float(cache_stats["total_size_bytes"]),
        )
    return stats


def _format_value(value: float) -> str:
    """整数不带小数点；小数去掉尾随 0（确定性，无 locale 依赖）。"""
    if value == int(value):
        return str(int(value))
    return f"{value:.6f}".rstrip("0").rstrip(".")


def render_metrics() -> str:
    """渲染 Prometheus 文本格式：固定顺序、无 label、无时间戳。"""
    stats = _process_stats()
    lines: list[str] = []

    def family(name: str, help_text: str, metric_type: str, value: float) -> None:
        lines.append(f"# HELP {name} {help_text}")
        lines.append(f"# TYPE {name} {metric_type}")
        lines.append(f"{name} {_format_value(value)}")

    family(
        "augmentor_metrics_pipeline_available",
        "1 = 管道与模型后端可用；0 = 不可用（其余指标此时为 0）",
        "gauge",
        1 if stats else 0,
    )
    family(
        "augmentor_response_cache_hits_total",
        "响应缓存命中次数（进程内）",
        "counter",
        stats.get("hits", 0.0),
    )
    family(
        "augmentor_response_cache_misses_total",
        "响应缓存未命中次数（进程内）",
        "counter",
        stats.get("misses", 0.0),
    )
    family(
        "augmentor_response_cache_entries",
        "响应缓存当前条目数",
        "gauge",
        stats.get("entries", 0.0),
    )
    family(
        "augmentor_response_cache_bytes",
        "响应缓存当前占用字节数",
        "gauge",
        stats.get("cache_bytes", 0.0),
    )
    family(
        "augmentor_model_retries_total",
        "模型后端重试次数（进程内）",
        "counter",
        stats.get("retries", 0.0),
    )
    family(
        "augmentor_model_generate_seconds_total",
        "模型生成累计耗时（秒，进程内）",
        "counter",
        stats.get("generate_seconds", 0.0),
    )
    return "\n".join(lines) + "\n"


def count_series(text: str) -> int:
    """样本行数（非注释、非空行）：序列数上限断言用。"""
    return sum(1 for line in text.splitlines() if line and not line.startswith("#"))


@router.get(
    "/metrics",
    include_in_schema=False,  # 运维出口，不是业务 API：不进 OpenAPI 契约
    response_class=PlainTextResponse,
    summary="Prometheus 文本指标",
)
async def metrics():
    """Prometheus 文本指标；METRICS_ENABLED=false 时 404（明确关闭）。"""
    if not metrics_enabled():
        raise HTTPException(status_code=404, detail="metrics disabled")
    return PlainTextResponse(render_metrics(), media_type=CONTENT_TYPE)
