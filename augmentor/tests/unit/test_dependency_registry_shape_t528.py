# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t528：依赖注册表坏形状的可诊断判决（来源：t516 只读巡检）

**缺陷形状**：六条 ``/api/system/dependency/*`` 端点第一步都新建
``DependencyManager``（``system_ops._dependency_manager``），构造时整份读注册表
⇒ 注册表内容一坏，六条全挂，连 DELETE 都救不回来：

* ``datasets.json`` 不是合法 JSON → 400，但文案不点名是哪个文件；
* ``datasets.json`` 顶层是数组 → ``AttributeError`` 落 500 固定文案；
* 条目缺必填字段 → ``TypeError`` 落 500；
* ``dependencies.json`` 条目带未知字段 → ``TypeError`` 落 500。

仓库自己的 A90 记录（``OPTIMIZATION_LOOP.md``）写明 ``dependencies.json`` 可由
SDK 或手写注册表触达 ⇒ 这不是假想的输入。

本文件的判据：坏形状必须收敛成**点名文件/条目/第几条**的 400，而且端点级
（GET datasets 与 DELETE dataset）实测同一条路；未知字段向前兼容（忽略 +
warning），缺必填字段仍然响亮。
"""

import json
import logging

import pytest
from fastapi.testclient import TestClient

from api.deps import API_KEY_ENV
from api.main import app
from augmentor.dependency import DependencyManager
from augmentor.exceptions import DataValidationError

DATASET_ENTRY = {
    "dataset_id": "ds-a",
    "name": "a",
    "description": "",
    "path": "a.json",
    "item_count": 1,
    "created_at": "2026-01-01T00:00:00",
    "updated_at": "2026-01-01T00:00:00",
}
DEPENDENCY_ENTRY = {"source_dataset": "a", "target_dataset": "b", "dependency_type": "derived"}


def _registry(tmp_path, datasets=None, dependencies=None):
    reg = tmp_path / "registry"
    reg.mkdir()
    if datasets is not None:
        (reg / "datasets.json").write_text(datasets, encoding="utf-8")
    if dependencies is not None:
        (reg / "dependencies.json").write_text(dependencies, encoding="utf-8")
    return reg


class TestBadShapesAreNamed:
    """四种坏形状：每条消息都要能指着人说「哪里坏了」"""

    def test_invalid_json_names_the_file(self, tmp_path):
        """坏 JSON：点名 datasets.json 与行列（改前不点名文件）"""
        reg = _registry(tmp_path, datasets="{not json")
        with pytest.raises(DataValidationError) as excinfo:
            DependencyManager(str(reg))
        message = str(excinfo.value)
        assert "datasets.json" in message
        assert "不是合法 JSON" in message and "第 1 行" in message

    def test_top_level_array_is_named(self, tmp_path):
        """顶层是数组：400 且点名文件与期望形状（改前 AttributeError → 500）"""
        reg = _registry(tmp_path, datasets="[]")
        with pytest.raises(DataValidationError) as excinfo:
            DependencyManager(str(reg))
        message = str(excinfo.value)
        assert "datasets.json" in message
        assert "顶层必须是对象" in message and "list" in message

    def test_entry_missing_fields_names_the_entry(self, tmp_path):
        """条目缺必填字段：点名条目 id 与缺失的字段（改前 TypeError → 500）"""
        reg = _registry(tmp_path, datasets=json.dumps({"abc": {"dataset_id": "abc"}}))
        with pytest.raises(DataValidationError) as excinfo:
            DependencyManager(str(reg))
        message = str(excinfo.value)
        assert "'abc'" in message and "字段不合法" in message
        # TypeError 原文点的是缺的字段名（dataset_id 给了，缺的是 name 等）
        assert "'name'" in message

    def test_dependency_unknown_field_names_the_index(self, tmp_path):
        """依赖边带未知字段：点名第 1 条与那个字段（改前 TypeError → 500）"""
        reg = _registry(
            tmp_path,
            dependencies=json.dumps([{**DEPENDENCY_ENTRY, "extra_field": 1}]),
        )
        with pytest.raises(DataValidationError) as excinfo:
            DependencyManager(str(reg))
        message = str(excinfo.value)
        assert "第 1 条" in message and "extra_field" in message


class TestUnknownDatasetFieldsForwardCompat:
    """未知字段：忽略 + warning，条目照常可用（新版 SDK 多写一格不炸旧服务端）"""

    def test_unknown_field_warns_and_entry_still_loads(self, tmp_path, caplog):
        body = {**DATASET_ENTRY, "future_field": 1}
        reg = _registry(tmp_path, datasets=json.dumps({"ds-a": body}))

        with caplog.at_level(logging.WARNING, logger="augmentor.dependency"):
            manager = DependencyManager(str(reg))

        assert manager.get_dataset("ds-a").name == "a"
        assert any(
            "future_field" in record.getMessage() for record in caplog.records
        ), "未知字段被静默丢弃了 ⇒ 至少要留一条 warning"


class TestEndpointsReturnActionable400:
    """端点级：注册表一坏，GET 与 DELETE 都回点名文件的 400，而不是 500"""

    @pytest.fixture
    def http(self, tmp_path, monkeypatch):
        root = tmp_path / "data"
        reg = root / ".dependency_registry"
        reg.mkdir(parents=True)
        (reg / "datasets.json").write_text("{not json", encoding="utf-8")
        monkeypatch.setenv("AUGMENTOR_DATA_ROOTS", str(root))
        monkeypatch.delenv(API_KEY_ENV, raising=False)
        monkeypatch.chdir(tmp_path)
        return TestClient(app)

    def test_get_datasets_is_400_and_names_the_file(self, http):
        response = http.get("/api/system/dependency/datasets")
        assert response.status_code == 400
        assert "datasets.json" in response.json()["detail"]

    def test_delete_dataset_is_400_not_500(self, http):
        """连删除都回 400：说明「坏注册表没有任何 API 修复入口」这条链是真实的"""
        response = http.delete("/api/system/dependency/datasets/ds-a")
        assert response.status_code == 400
        assert "datasets.json" in response.json()["detail"]
