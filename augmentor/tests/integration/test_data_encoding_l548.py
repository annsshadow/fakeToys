# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t548 / t538-F2：非 UTF-8 数据集必须 400 点名编码，而不是 500 UnicodeDecodeError。

根因：`api/deps.py::_read_json_with_retry` 只接 PermissionError / FileNotFoundError，
`read_items` 只接 JSONDecodeError；GBK / UTF-16 文件在 `open(encoding="utf-8")` 的
`f.read()` 处抛 UnicodeDecodeError → 路由折成 500。
`augmentor/pipeline.py::analyze_dataset` 是同一读法（先被 t547 的前置形状判决挡住，
SDK 直调仍会崩）。
"""

import json
from pathlib import Path

import pytest

AI_DIR = Path(__file__).resolve().parent.parent.parent


@pytest.fixture
def data_env(tmp_path, monkeypatch):
    import os

    from fastapi.testclient import TestClient

    from augmentor import AugmentorPipeline, load_config
    from augmentor.checkpoint import CheckpointManager
    from augmentor.versioning import VersionManager

    import api.deps as deps
    from api.main import app

    monkeypatch.chdir(tmp_path)
    config = load_config(str(AI_DIR / "config.yaml"))
    config.versioning.storage_dir = str(tmp_path / "versions")
    instance = AugmentorPipeline(config)
    instance.version_manager = VersionManager(storage_dir=str(tmp_path / "versions"))
    instance.checkpoint_manager = CheckpointManager(checkpoint_dir=str(tmp_path / "checkpoints"))
    monkeypatch.setattr(deps, "_pipeline", instance)

    items = [{"instruction": "中文指令", "input": "", "output": "答案"}]
    text = json.dumps(items, ensure_ascii=False)
    root = Path(os.getcwd())
    (root / "gbk.json").write_bytes(text.encode("gbk"))
    (root / "utf16.json").write_bytes(text.encode("utf-16"))
    (root / "good.json").write_text(text, encoding="utf-8")
    yield TestClient(app), tmp_path, instance


class TestNonUtf8DatasetIs400:
    @pytest.mark.parametrize("name", ["gbk.json", "utf16.json"])
    def test_load_names_the_encoding_not_500(self, data_env, name):
        client, _, _ = data_env
        response = client.get(f"/api/data/load/{name}")
        assert response.status_code == 400, response.text[:200]
        detail = response.json()["detail"]
        assert "UTF-8" in detail
        assert "编码" in detail
        assert name in detail

    def test_analyze_is_400_too(self, data_env):
        client, _, _ = data_env
        response = client.get("/api/analyze/gbk.json")
        assert response.status_code == 400, response.text[:200]
        assert "UTF-8" in response.json()["detail"]

    def test_valid_utf8_chinese_is_still_200(self, data_env):
        client, _, _ = data_env
        response = client.get("/api/data/load/good.json")
        assert response.status_code == 200, response.text[:200]
        assert response.json()["total"] == 1

    def test_pipeline_direct_read_raises_a_domain_error(self, data_env):
        from augmentor import DataLoadError

        _, tmp_path, instance = data_env
        with pytest.raises(DataLoadError) as excinfo:
            instance.analyze_dataset(str(tmp_path / "gbk.json"))
        assert "UTF-8" in str(excinfo.value)
