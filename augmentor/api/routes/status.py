# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""服务状态 API 路由

综合报告健康、版本、模型后端可用性与可选依赖诊断。
"""

import logging

from fastapi import APIRouter; from fastapi.responses import JSONResponse  # L333/A381 降级 503 仍回同形响应体
from pydantic import BaseModel
from typing import Optional

from ..deps import get_pipeline
from augmentor import __version__
from augmentor.diagnostics import check_dependencies

logger = logging.getLogger(__name__)
router = APIRouter(tags=["status"])


class ResponseCacheStats(BaseModel):
    """磁盘响应缓存的只读读数（`DiskCache.stats` 的安全子集）

    ⚠️ 不含 `cache_dir`：那是服务端部署路径，只读状态端点原样回显它
    等于把部署根交给任何能打这个端点的人（与 A155① 同一口径）。
    """
    entries: int
    total_size_bytes: int
    max_bytes: Optional[int]
    hits: int
    misses: int
    hit_rate: float


class StatusResponse(BaseModel):
    """状态响应结构

    `model_retry_count` / `model_retry_wait_seconds`（L66 后端重试统计的 API 出口）
    与 `model_generate_seconds`（2026-10-24：真实 API 调用累计耗时）放在这里而非
    `/api/health`：health 被容器探针依赖、明令「不加会阻塞或可能失败的
    字段」，而 status 本就在 try 里读 `p.model_backend`。管道缺失时几键为 `None`
    （区分「没有后端」与「后端重试过 0 次」）。

    `response_cache` 是磁盘响应缓存的只读读数（t339）：命中/未命中、条数与容量。
    没有后端或没启用缓存时为 `None`（不编 0）；缓存目录这类部署路径刻意不回显。
    """
    status: str
    version: str
    model_default: str
    model_available: bool
    model_retry_count: Optional[int]
    model_retry_wait_seconds: Optional[float]
    model_generate_seconds: Optional[float]
    response_cache: Optional[ResponseCacheStats] = None
    dependencies: dict


class HealthResponse(BaseModel):
    """健康检查响应结构

    只含存活信号与版本号：容器探针与前端启动检查依赖它，
    因此不要往里加会阻塞或可能失败的字段。
    """
    status: str
    version: str


@router.get("/api/status", response_model=StatusResponse, summary="服务综合状态")
async def get_status():
    """获取服务综合状态；L333/A381：管道不可用回 503，响应体键集不变"""
    degraded = False  # L333/A381：降级标志，唯一写入点在下面 except 里
    model_retry_count = model_retry_wait_seconds = None
    model_generate_seconds = None
    response_cache = None
    try:
        p = get_pipeline()
        default_model = p.config.default_model
        model_available = p.model_backend is not None
        if p.model_backend is not None:
            model_retry_count = p.model_backend.retry_count
            model_retry_wait_seconds = p.model_backend.retry_wait_seconds
            model_generate_seconds = p.model_backend.total_generate_seconds
            # t290 的 DiskCache 命中读数在这里第一次有 API 出口。只读：
            # stats 读计数与目录大小，不改计数、不触发模型调用、不建缓存。
            cache = getattr(p.model_backend, "response_cache", None)
            if cache is not None:
                stats = cache.stats
                response_cache = ResponseCacheStats(
                    entries=stats["entries"],
                    total_size_bytes=stats["total_size_bytes"],
                    max_bytes=stats["max_bytes"],
                    hits=stats["hits"],
                    misses=stats["misses"],
                    hit_rate=stats["hit_rate"],
                )
    except Exception as e:
        # 原文只落服务端日志、不进响应体，与 `deps` 的 500 支同一口径；从前这一格连日志都不留
        logger.warning(f"读取管道状态失败，按模型后端不可用回执: {e}")
        degraded, default_model = True, "unknown"
        model_available = False

    status_code = 503 if degraded else 200  # L333/A381
    payload = StatusResponse(
        status="ok",
        version=__version__,
        model_default=default_model,
        model_available=model_available,
        model_retry_count=model_retry_count, model_retry_wait_seconds=model_retry_wait_seconds,
        model_generate_seconds=model_generate_seconds,
        response_cache=response_cache,
        dependencies=check_dependencies().to_dict(),
    ).model_dump()
    return JSONResponse(status_code=status_code, content=payload)
