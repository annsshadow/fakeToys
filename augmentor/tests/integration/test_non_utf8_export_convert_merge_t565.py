# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t565 / t559 Finding1：export / convert / merge 读非 UTF-8 数据集必须 400，不是 500。

根因链：``pipeline.export_dataset`` 流式读、``converter._read_file`` 与
``dataset_ops.merge_files`` 直接 ``open(encoding="utf-8")``，``UnicodeDecodeError``
不在 ``CLIENT_FAULT_TYPES`` ⇒ ``to_http_error`` / ``raise_boundary_error`` 落 500。

修复走方案 A（门口两把收敛函数各加 ``UnicodeDecodeError`` 窄口）：400 + 两把门口
逐字同源的固定文案「数据文件不是 UTF-8 编码（第 N 字节起无法解码）」，不回解码器
英文原文（A155①），也不放宽 ``ValueError`` 泛档（A386）。本文件零 ``parametrize``。
"""

import json
import os
import re
from pathlib import Path

import pytest
from fastapi import HTTPException

AI_DIR = Path(__file__).resolve().parent.parent.parent

DETAIL_RE = re.compile(r"^数据文件不是 UTF-8 编码（第 (\d+) 字节起无法解码）$")


def _expected_detail(raw: bytes) -> str:
    try:
        raw.decode("utf-8")
    except UnicodeDecodeError as exc:
        return f"数据文件不是 UTF-8 编码（第 {exc.start} 字节起无法解码）"
    raise AssertionError("测试语料本身必须不是合法 UTF-8")


def _assert_fixed_400(response, tmp_path: Path, expected: str) -> str:
    assert response.status_code == 400, f"实得 {response.status_code}: {response.text[:200]}"
    detail = response.json()["detail"]
    assert detail == expected, detail
    assert DETAIL_RE.match(detail), detail
    # 不泄漏解码器英文原文与服务器目录。
    assert "codec" not in detail
    assert str(tmp_path) not in detail
    return detail


@pytest.fixture
def data_env(tmp_path, monkeypatch):
    from fastapi.testclient import TestClient

    from augmentor import AugmentorPipeline, load_config
    from augmentor.checkpoint import CheckpointManager
    from augmentor.versioning import VersionManager

    import api.deps as deps
    from api.main import app

    monkeypatch.chdir(tmp_path)
    monkeypatch.setenv("AUGMENTOR_DATA_ROOTS", str(tmp_path))
    monkeypatch.delenv("AUGMENTOR_API_KEY", raising=False)
    monkeypatch.setattr(deps, "_read_allowed_roots_cache", None, raising=False)
    config = load_config(str(AI_DIR / "config.yaml"))
    config.versioning.storage_dir = str(tmp_path / "versions")
    instance = AugmentorPipeline(config)
    instance.version_manager = VersionManager(storage_dir=str(tmp_path / "versions"))
    instance.checkpoint_manager = CheckpointManager(checkpoint_dir=str(tmp_path / "checkpoints"))
    monkeypatch.setattr(deps, "_pipeline", instance)

    items = [{"instruction": "你好世界", "input": "", "output": "回答"}]
    text = json.dumps(items, ensure_ascii=False)
    gbk_raw = text.encode("gbk")
    (tmp_path / "gbk.json").write_bytes(gbk_raw)
    (tmp_path / "good.json").write_text(text, encoding="utf-8")
    yield TestClient(app), tmp_path, gbk_raw


def _export_body(name: str) -> dict:
    return {"input_file": name, "output_dir": "out_dir", "formats": ["jsonl"]}


def _convert_body(name: str, out_name: str, target: str) -> dict:
    return {"input_file": name, "output_file": out_name, "target_format": target}


def _merge_body(names: list) -> dict:
    return {"inputs": names, "output_file": "merged.json"}


class TestNonUtf8ExportConvertMergeAre400:
    def test_export_non_utf8_is_400_fixed_detail(self, data_env):
        client, tmp_path, gbk_raw = data_env
        expected = _expected_detail(gbk_raw)
        response = client.post("/api/data/export", json=_export_body("gbk.json"))
        _assert_fixed_400(response, tmp_path, expected)

    def test_convert_non_utf8_jsonl_and_xlsx_share_one_detail(self, data_env):
        client, tmp_path, gbk_raw = data_env
        expected = _expected_detail(gbk_raw)
        for target, out_name in (("jsonl", "out_t565.jsonl"), ("xlsx", "out_t565.xlsx")):
            response = client.post(
                "/api/dataset/convert",
                json=_convert_body("gbk.json", out_name, target),
            )
            _assert_fixed_400(response, tmp_path, expected)
            assert not (tmp_path / out_name).exists(), f"{target} 失败后不应落产物"

    def test_merge_non_utf8_is_400_and_writes_no_output(self, data_env):
        client, tmp_path, gbk_raw = data_env
        expected = _expected_detail(gbk_raw)
        response = client.post(
            "/api/dataset/merge", json=_merge_body(["good.json", "gbk.json"])
        )
        _assert_fixed_400(response, tmp_path, expected)
        assert not (tmp_path / "merged.json").exists()

    def test_four_endpoints_return_byte_identical_detail(self, data_env):
        client, tmp_path, gbk_raw = data_env
        expected = _expected_detail(gbk_raw)
        calls = [
            client.post("/api/data/export", json=_export_body("gbk.json")),
            client.post("/api/dataset/convert", json=_convert_body("gbk.json", "a.jsonl", "jsonl")),
            client.post("/api/dataset/convert", json=_convert_body("gbk.json", "b.xlsx", "xlsx")),
            client.post("/api/dataset/merge", json=_merge_body(["gbk.json"])),
        ]
        details = [_assert_fixed_400(r, tmp_path, expected) for r in calls]
        assert len(set(details)) == 1, details


class TestValidUtf8AndNarrownessHold:
    def test_four_endpoints_valid_utf8_still_200(self, data_env):
        client, _, _ = data_env
        calls = [
            ("export", client.post("/api/data/export", json=_export_body("good.json"))),
            ("convert-jsonl", client.post(
                "/api/dataset/convert",
                json=_convert_body("good.json", "ok_out.jsonl", "jsonl"))),
            ("convert-xlsx", client.post(
                "/api/dataset/convert",
                json=_convert_body("good.json", "ok_out.xlsx", "xlsx"))),
            ("merge", client.post("/api/dataset/merge", json=_merge_body(["good.json"]))),
        ]
        for label, response in calls:
            assert response.status_code == 200, f"{label}: {response.status_code} {response.text[:200]}"

    def test_utf16_bom_offset_zero_is_also_400(self, data_env):
        client, tmp_path, _ = data_env
        raw = json.dumps([{"instruction": "中", "output": "答"}], ensure_ascii=False).encode("utf-16")
        (tmp_path / "utf16.json").write_bytes(raw)
        response = client.post("/api/data/export", json=_export_body("utf16.json"))
        _assert_fixed_400(response, tmp_path, _expected_detail(raw))

    def test_gate_narrowness_and_no_valueerror_widening(self):
        from api.deps import INTERNAL_ERROR_DETAIL, raise_boundary_error, to_http_error

        exc = UnicodeDecodeError("utf-8", b"\xff", 0, 1, "invalid start byte")
        expected = "数据文件不是 UTF-8 编码（第 0 字节起无法解码）"
        assert to_http_error(exc).status_code == 400
        assert to_http_error(exc).detail == expected
        with pytest.raises(HTTPException) as excinfo:
            raise_boundary_error(exc)
        assert excinfo.value.status_code == 400
        assert excinfo.value.detail == expected

        # A386 窄口纪律：普通 ValueError / TypeError / RuntimeError 仍落 500 固定文案。
        for other in (ValueError("bad"), TypeError("bad"), RuntimeError("bad")):
            assert to_http_error(other).status_code == 500
            assert to_http_error(other).detail == INTERNAL_ERROR_DETAIL
            with pytest.raises(HTTPException) as excinfo:
                raise_boundary_error(other)
            assert excinfo.value.status_code == 500
            assert excinfo.value.detail == INTERNAL_ERROR_DETAIL
