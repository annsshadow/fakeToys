# Copyright (C) 2026 annsshadow
# SPDX-License-Identifier: AGPL-3.0-or-later

"""t362：导出产物带数据集卡（README.md）+ manifest.json 的契约测试。

对应 research 候选 5（S，可证伪）：
    * 导出目录同时产出 README.md（来源/字段/条数/许可占位/已知缺陷限制）与
      manifest.json（split/字段/条数/逐文件 sha256/导出时间/版本引用）；
    * 离线导出零网络；
    * 没有模板时仍产出最小卡；
    * 旧导出格式/调用方不变（向后兼容）。

每条用例都编码「为什么」：一旦有人删掉 README、漏掉某个 split、把 sha256 写成
假值、偷偷发起网络请求、或缺模板就不产卡，对应用例必须转红。
"""

import hashlib
import json
import socket

import pytest

from augmentor.export import Exporter
from augmentor.export_enhanced import ExportFormat
from augmentor.dataset_card import (
    MANIFEST_SCHEMA_VERSION,
    export_dataset_bundle,
    file_sha256,
)


def _sample():
    return [
        {"instruction": "问题一", "input": "", "output": "回答一"},
        {"instruction": "问题二", "input": "上下文", "output": "回答二"},
    ]


def _read_manifest(out):
    return json.loads((out / "manifest.json").read_text(encoding="utf-8"))


class TestDatasetCardBundle:
    def test_bundle_produces_data_readme_manifest(self, tmp_path):
        """一次导出必须同时留下数据文件、README.md 与 manifest.json。"""
        exporter = Exporter()
        export_dataset_bundle(
            exporter, {"train": _sample()}, tmp_path, formats=["jsonl"]
        )
        assert (tmp_path / "README.md").is_file()
        assert (tmp_path / "manifest.json").is_file()
        assert (tmp_path / "train" / "data.jsonl").is_file()

    def test_manifest_structure_counts_and_fields(self, tmp_path):
        """manifest 要带 schema/时间/版本/split 条数与字段，不能只是空壳。"""
        export_dataset_bundle(
            Exporter(),
            {"train": _sample()},
            tmp_path,
            formats=["jsonl"],
            exported_at="2026-12-19T00:00:00Z",
            generator_version="9.9.9",
        )
        m = _read_manifest(tmp_path)
        assert m["schema_version"] == MANIFEST_SCHEMA_VERSION
        assert m["exported_at"] == "2026-12-19T00:00:00Z"
        assert m["generator"] == {"name": "augmentor", "version": "9.9.9"}
        assert m["source"]  # 占位也要有值
        assert m["license"]  # 许可占位
        train = m["splits"]["train"]
        assert train["item_count"] == 2
        assert train["fields"] == ["instruction", "input", "output"]
        assert train["files"]  # 每个 split 至少一条文件记录

    def test_manifest_sha256_matches_actual_bytes(self, tmp_path):
        """逐文件 sha256 必须与落盘字节一致；篡改文件后校验必须失败。"""
        export_dataset_bundle(
            Exporter(), {"train": _sample()}, tmp_path, formats=["jsonl"]
        )
        m = _read_manifest(tmp_path)
        for entry in m["files"]:
            target = tmp_path / entry["path"]
            assert target.is_file()
            assert entry["sha256"] == hashlib.sha256(target.read_bytes()).hexdigest()
            assert entry["bytes"] == target.stat().st_size
        # 可证伪：篡改后 file_sha256 结果不再等于 manifest 记录
        first = tmp_path / m["files"][0]["path"]
        first.write_bytes(first.read_bytes() + b"\n")
        assert file_sha256(first) != m["files"][0]["sha256"]

    def test_missing_template_still_emits_minimal_card(self, tmp_path):
        """模板路径给错 / 文件不存在时仍产出最小卡，不许整段失败或跳过 README。"""
        export_dataset_bundle(
            Exporter(),
            {"train": _sample()},
            tmp_path,
            formats=["jsonl"],
            template_path=str(tmp_path / "not-there.md"),
        )
        readme = (tmp_path / "README.md").read_text(encoding="utf-8")
        for token in ("来源", "字段", "条数", "许可", "限制"):
            assert token in readme, token
        assert "train" in readme
        assert _read_manifest(tmp_path)["used_template"] is False

    def test_custom_template_renders(self, tmp_path):
        """提供模板时用模板内容渲染，manifest 记录 used_template=True。"""
        tpl = tmp_path / "tpl.md"
        tpl.write_text(
            "# {{DATASET_NAME}}\n来源：{{SOURCE}}\n许可：{{LICENSE}}\n"
            "时间：{{EXPORTED_AT}}\n{{SPLITS_TABLE}}\n{{FILE_TABLE}}\n",
            encoding="utf-8",
        )
        export_dataset_bundle(
            Exporter(),
            {"train": _sample()},
            tmp_path / "bundle",
            formats=["jsonl"],
            template_path=str(tpl),
            dataset_name="demo",
        )
        readme = (tmp_path / "bundle" / "README.md").read_text(encoding="utf-8")
        assert "# demo" in readme
        assert _read_manifest(tmp_path / "bundle")["used_template"] is True

    def test_empty_data_still_emits_card_and_manifest(self, tmp_path):
        """空数据（split 存在但 0 条）仍要有卡与 manifest，条数为 0、字段为空。"""
        export_dataset_bundle(
            Exporter(), {"train": []}, tmp_path, formats=["jsonl"]
        )
        assert (tmp_path / "README.md").is_file()
        assert (tmp_path / "train" / "data.jsonl").is_file()
        m = _read_manifest(tmp_path)
        assert m["splits"]["train"]["item_count"] == 0
        assert m["splits"]["train"]["fields"] == []

    def test_multiple_splits_are_all_recorded(self, tmp_path):
        """多 split 时每个 split 都进 manifest / README，不能只写第一个。"""
        export_dataset_bundle(
            Exporter(),
            {"train": _sample(), "test": _sample()[:1]},
            tmp_path,
            formats=["alpaca"],
        )
        m = _read_manifest(tmp_path)
        assert set(m["splits"]) == {"train", "test"}
        assert m["splits"]["test"]["item_count"] == 1
        readme = (tmp_path / "README.md").read_text(encoding="utf-8")
        assert "train" in readme and "test" in readme

    def test_offline_no_network(self, tmp_path, monkeypatch):
        """离线导出：把网络原语换成炸弹，导出仍须成功。"""
        def boom(*args, **kwargs):
            raise AssertionError("offline export touched the network")

        monkeypatch.setattr(socket.socket, "connect", boom)
        monkeypatch.setattr(socket, "create_connection", boom)
        export_dataset_bundle(
            Exporter(), {"train": _sample()}, tmp_path, formats=["jsonl"]
        )
        assert (tmp_path / "manifest.json").is_file()

    def test_defaults_are_placeholders_no_real_secrets(self, tmp_path):
        """默认来源/许可是占位符，不写真实域名或密钥。"""
        export_dataset_bundle(
            Exporter(), {"train": _sample()}, tmp_path, formats=["jsonl"]
        )
        m = _read_manifest(tmp_path)
        assert "http" not in m["source"].lower()
        assert m["license"]
        blob = json.dumps(m, ensure_ascii=False)
        assert "@" not in blob  # 不是邮箱/凭据样式

    def test_explicit_metadata_overrides_placeholders(self, tmp_path):
        """显式传入的来源/许可/限制要覆盖占位符（覆盖默认分支的另一侧）。"""
        export_dataset_bundle(
            Exporter(),
            {"train": _sample()},
            tmp_path,
            formats=["jsonl"],
            source="内部合成数据",
            license_name="CC-BY-4.0",
            known_limitations=["仅用于测试"],
        )
        m = _read_manifest(tmp_path)
        assert m["source"] == "内部合成数据"
        assert m["license"] == "CC-BY-4.0"
        assert m["known_limitations"] == ["仅用于测试"]

    def test_illegal_split_name_rejected(self, tmp_path):
        """含路径分隔符的 split 名要在落盘前被拒绝，防越权写。"""
        with pytest.raises(ValueError, match="非法的 split 名称"):
            export_dataset_bundle(
                Exporter(), {"../escape": _sample()}, tmp_path, formats=["jsonl"]
            )

    def test_legacy_exporter_unchanged(self, tmp_path):
        """向后兼容：旧 Exporter 三种入口的返回与产物保持原样。"""
        exporter = Exporter()
        assert exporter.export(_sample(), str(tmp_path / "one.jsonl"), "jsonl") == "jsonl"
        assert (tmp_path / "one.jsonl").is_file()
        many = exporter.export_all_formats(_sample(), str(tmp_path / "all"), use_parallel=False)
        assert set(many) == {fmt.value for fmt in (
            ExportFormat.JSONL, ExportFormat.LLAMA_FACTORY, ExportFormat.ALPACA,
            ExportFormat.SHARE_GPT, ExportFormat.CHATML, ExportFormat.CSV,
        )}
        batch = exporter.export_batch(
            {"train": _sample()}, str(tmp_path / "batch"),
            formats=["jsonl"], use_parallel=False,
        )
        assert batch["train"]["jsonl"].endswith("train_jsonl.json")
