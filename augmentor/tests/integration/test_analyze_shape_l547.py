# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t547 / t538-F1：/api/analyze 对坏形状文件必须 400，而不是 500。

根因：`analyze_dataset` 自己 open+json.load，绕过 read_items / assert_dataset_shape；
顶层是对象时 dict 被当成条目迭代出键字符串，`item.get` 抛 AttributeError → 500。
判据：与 /api/data/load 同一份形状判决（detail 完全同款）。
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

    Path(os.getcwd(), "obj.json").write_text(
        json.dumps({"instruction": "x", "output": "y"}, ensure_ascii=False),
        encoding="utf-8",
    )
    yield TestClient(app), tmp_path


def test_analyze_top_level_object_is_400_same_as_load(data_env):
    client, _ = data_env
    load = client.get("/api/data/load/obj.json")
    assert load.status_code == 400, load.text[:200]

    analyze = client.get("/api/analyze/obj.json")
    assert analyze.status_code == 400, analyze.text[:200]
    assert analyze.json()["detail"] == load.json()["detail"]


def test_analyze_does_not_cache_whole_dataset(data_env, monkeypatch):
    """PR #453 review：/api/analyze 前置校验不得把整份数据留在 LRU 缓存里"""
    import json

    import api.deps as deps

    client, tmp_path = data_env
    path = tmp_path / "bulk.json"
    path.write_text(json.dumps([{"instruction": "x", "output": "y"}]), encoding="utf-8")

    monkeypatch.setattr(deps, "_DATA_READ_CACHE", deps.OrderedDict())
    response = client.get("/api/analyze/bulk.json")
    assert response.status_code == 200, response.text[:200]
    assert not deps._DATA_READ_CACHE
