# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t40：``POST /api/cache/response/clear`` 的两条错误支。

``api/routes/status.py`` 的收尾是 ``except HTTPException: raise`` + ``except Exception:
raise_internal_error``。既有测试只覆盖了成功与「没有缓存」两条路，于是：

* 4xx 判决（如路径越界）是否真能到达客户端；
* 未分类异常是否被收成固定文案的 500（而不是把原文里可能出现的部署路径回给客户端）

都没有尺子。这里用 ``TestClient`` 直接钉这两条。
"""

from fastapi import HTTPException
from fastapi.testclient import TestClient

from api.deps import INTERNAL_ERROR_DETAIL
from api.main import app


def _clear(monkeypatch, raiser):
    import api.routes.status as status_route

    monkeypatch.setattr(status_route, "get_pipeline", raiser)
    return TestClient(app).post("/api/cache/response/clear")


def test_http_exception_from_pipeline_reaches_the_client(monkeypatch):
    """``get_pipeline`` 抛的 HTTPException 必须原样透出，不能被降级成 500"""

    def boom():
        raise HTTPException(status_code=403, detail="目录不在白名单")

    response = _clear(monkeypatch, boom)

    assert response.status_code == 403
    assert response.json()["detail"] == "目录不在白名单"


def test_unexpected_error_is_sanitized_to_500(monkeypatch):
    """未分类异常：客户端只拿固定文案，内部原文不进响应体"""

    def boom():
        raise RuntimeError("磁盘写满：D:\\srv\\secret\\cache")

    response = _clear(monkeypatch, boom)

    assert response.status_code == 500
    assert response.json()["detail"] == INTERNAL_ERROR_DETAIL
    assert "secret" not in response.text and "磁盘写满" not in response.text