# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t40：依赖注册表两条写端点（注销 / 建边）的错误支。

``api/routes/system_ops.py`` 里这两只端点都是 ``except HTTPException: raise`` +
``except Exception: raise to_http_error``。既有测试跑的是成功与幂等路径，两条错误支没有尺子：

* 参数/白名单判决（HTTPException）必须原样到达客户端；
* 未分类异常必须收敛成固定文案的 500。
"""

from fastapi import HTTPException
from fastapi.testclient import TestClient

from api.deps import INTERNAL_ERROR_DETAIL
from api.main import app

DELETE_URL = "/api/system/dependency/datasets/ds-1"
EDGE_URL = "/api/system/dependency/edges"
EDGE_BODY = {"source_dataset": "a", "target_dataset": "b", "dependency_type": "derived"}


def _call(monkeypatch, raiser):
    """把 ``_dependency_manager`` 换成给定 raiser，返回两只端点的响应"""
    from api.routes import system_ops

    monkeypatch.setattr(system_ops, "_dependency_manager", raiser)
    client = TestClient(app)
    return (
        client.delete(DELETE_URL),
        client.post(EDGE_URL, json=EDGE_BODY),
    )


def test_http_exception_reaches_the_client(monkeypatch):
    """注销与建边都必须原样透出 4xx（这里用 400 + 可行动文案）"""

    def boom(_registry_path):
        raise HTTPException(status_code=400, detail="registry_path 不能为空")

    deleted, created = _call(monkeypatch, boom)

    assert deleted.status_code == 400
    assert deleted.json()["detail"] == "registry_path 不能为空"
    assert created.status_code == 400
    assert created.json()["detail"] == "registry_path 不能为空"


def test_unexpected_error_is_sanitized_to_500(monkeypatch):
    """未分类异常：两只端点都只回固定文案，内部原文不进响应体"""

    def boom(_registry_path):
        raise RuntimeError("注册表损坏：D:\\srv\\secret\\registry.json")

    deleted, created = _call(monkeypatch, boom)

    for response in (deleted, created):
        assert response.status_code == 500
        assert response.json()["detail"] == INTERNAL_ERROR_DETAIL
        assert "secret" not in response.text and "注册表损坏" not in response.text