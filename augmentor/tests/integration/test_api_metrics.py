# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""metrics 端点测试：Prometheus 文本、开关、无 label、序列上限与 AST 守卫。"""

import ast
import re
from pathlib import Path
from types import SimpleNamespace

import pytest

FORBIDDEN_LABELS = {
    "user_id",
    "person_id",
    "path",
    "host",
    "request_id",
    "session_id",
    "url",
    "route",
    "ip",
    "email",
    "tenant_id",
}

METRICS_SOURCE = Path(__file__).resolve().parents[2] / "api" / "routes" / "metrics.py"


def label_names(source: str) -> set[str]:
    """从源码的字符串常量里抽出 `name="..."` 形的 label 名（AST 静态扫描）。"""
    names: set[str] = set()
    for node in ast.walk(ast.parse(source)):
        if isinstance(node, ast.Constant) and isinstance(node.value, str):
            for match in re.finditer(r'\b([A-Za-z_][A-Za-z0-9_]*)\s*=\s*"', node.value):
                names.add(match.group(1))
    return names


@pytest.fixture
def client_with_backend(tmp_path, monkeypatch):
    """真实 DiskCache + 假模型后端（只提供 metrics 读到的属性）。"""
    from fastapi.testclient import TestClient

    from augmentor.cache import DiskCache

    from api import deps
    from api.main import app

    cache = DiskCache(cache_dir=str(tmp_path / "cache"), max_bytes=1024 * 1024)
    cache.set("k", {"v": 1})
    cache.get("k")  # 命中
    cache.get("missing")  # 未命中
    backend = SimpleNamespace(
        response_cache=cache, retry_count=3, total_generate_seconds=1.25
    )
    monkeypatch.setattr(deps, "_pipeline", SimpleNamespace(model_backend=backend))
    return TestClient(app)


class TestMetricsEndpoint:
    def test_returns_prometheus_text(self, client_with_backend):
        response = client_with_backend.get("/metrics")
        assert response.status_code == 200
        assert response.headers["content-type"].startswith("text/plain")
        body = response.text
        for name in (
            "augmentor_response_cache_hits_total",
            "augmentor_response_cache_misses_total",
            "augmentor_response_cache_entries",
            "augmentor_response_cache_bytes",
            "augmentor_model_retries_total",
            "augmentor_model_generate_seconds_total",
            "augmentor_metrics_pipeline_available",
        ):
            assert f"# HELP {name} " in body
            assert f"# TYPE {name} " in body

    def test_values_come_from_process_stats(self, client_with_backend):
        body = client_with_backend.get("/metrics").text
        assert "augmentor_response_cache_hits_total 1" in body
        assert "augmentor_response_cache_misses_total 1" in body
        assert "augmentor_response_cache_entries 1" in body
        assert "augmentor_model_retries_total 3" in body
        assert "augmentor_model_generate_seconds_total 1.25" in body
        assert "augmentor_metrics_pipeline_available 1" in body

    def test_no_labels_on_any_sample(self, client_with_backend):
        for line in client_with_backend.get("/metrics").text.splitlines():
            if line and not line.startswith("#"):
                assert "{" not in line, f"样本行不允许 label：{line}"

    def test_series_count_within_cap(self, client_with_backend):
        from api.routes import metrics as metrics_module

        text = client_with_backend.get("/metrics").text
        assert metrics_module.count_series(text) <= metrics_module.MAX_SERIES

    def test_render_is_deterministic(self, client_with_backend):
        from api.routes import metrics as metrics_module

        assert metrics_module.render_metrics() == metrics_module.render_metrics()

    @pytest.mark.parametrize("value", ["false", "FALSE", "0", "no", "off"])
    def test_disabled_returns_404(self, client_with_backend, monkeypatch, value):
        monkeypatch.setenv("METRICS_ENABLED", value)
        assert client_with_backend.get("/metrics").status_code == 404

    @pytest.mark.parametrize("value", ["true", "1", "yes", "on", ""])
    def test_enabled_values(self, client_with_backend, monkeypatch, value):
        monkeypatch.setenv("METRICS_ENABLED", value)
        assert client_with_backend.get("/metrics").status_code == 200

    def test_pipeline_unavailable_reports_zero(self, monkeypatch):
        from fastapi.testclient import TestClient

        import api.routes.metrics as metrics_module
        from api.main import app

        def _boom():
            raise RuntimeError("no pipeline")

        monkeypatch.setattr(metrics_module, "get_pipeline", _boom)
        response = TestClient(app).get("/metrics")
        assert response.status_code == 200
        assert "augmentor_metrics_pipeline_available 0" in response.text
        assert "augmentor_response_cache_hits_total 0" in response.text

    def test_backend_without_cache_reports_zero(self, monkeypatch):
        from fastapi.testclient import TestClient

        from api import deps
        from api.main import app

        monkeypatch.setattr(deps, "_pipeline", SimpleNamespace(model_backend=None))
        body = TestClient(app).get("/metrics").text
        assert "augmentor_metrics_pipeline_available 0" in body
        assert "augmentor_response_cache_entries 0" in body


class TestMetricsCardinalityGuard:
    def test_real_source_has_no_high_cardinality_labels(self):
        labels = label_names(METRICS_SOURCE.read_text(encoding="utf-8"))
        assert not (labels & FORBIDDEN_LABELS), (
            f"高基数 label：{sorted(labels & FORBIDDEN_LABELS)}"
        )

    def test_guard_detects_injected_user_id_label(self):
        injected = """
def render(user):
    return f'augmentor_requests_total{{user_id="{user}"}} 1'
"""
        assert "user_id" in label_names(injected) & FORBIDDEN_LABELS
